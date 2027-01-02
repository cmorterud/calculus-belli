//! Builders at their tasks: arms reaching out, the post each takes round a structure, and finding
//! something to do on patrol or standing by.

use super::*;

/// The result of looking at a builder's first task.
enum TaskStep {
    Done,
    Work { target: SimId, kind: WorkKind },
    Reclaim { target: SimId, entity: hecs::Entity },
    /// Reclaim a unit or structure of its own player's.
    Salvage { target: SimId, entity: hecs::Entity },
    MoveTo(Vec2Fp),
    Wait,
}

/// How long a builder a few steps from its post round a structure may take over them, before it
/// works from where it stands.
const POST_PATIENCE_TICKS: u32 = 60;

/// The most rings of builders round a structure; any more wait their turn.
const POST_RINGS: u32 = 12;

/// The structure a builder's task has it stand by and work on, which it takes a post round
/// (`SimWorld::claim_post`).
fn post_target(task: BuildTask) -> Option<SimId> {
    match task {
        BuildTask::Assist { target } | BuildTask::Repair { target } | BuildTask::Finish { target, .. } | BuildTask::Reclaim { target } => Some(target),
        // A capture closes in on the enemy by the shortest way.
        BuildTask::Capture { .. } | BuildTask::Build { .. } | BuildTask::Walk { .. } => None,
    }
}

impl SimWorld {
    fn within(&self, here: Vec2Fp, there: Vec2Fp, range: Fp) -> bool {
        here.distance_squared(&there) <= wide_mul(range, range)
    }

    /// Reaches a builder's arms out a tick further, as it stands at its work: whether they were
    /// already all the way out, so that it can work this tick.
    fn reach_out_arms(&mut self, entity: hecs::Entity) -> bool {
        let mut builder = self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders");
        builder.arms_held = true;
        if builder.arms >= builder.arm_ticks {
            return true;
        }
        builder.arms += 1;
        false
    }

    /// Folds a builder's arms back a tick, if it did not stand at its work this tick and is
    /// moving or has nothing left to do. One waiting by its task, such as a factory it helps
    /// that has nothing queued yet, keeps them out.
    pub(super) fn fold_unheld_arms(&mut self, entity: hecs::Entity) {
        let moving = self.ecs.get::<&Order>(entity).is_ok_and(|order| order.kind != OrderKind::Idle);
        let mut builder = self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders");
        if !builder.arms_held && builder.arms > 0 && (moving || builder.tasks.is_empty()) {
            builder.arms -= 1;
        }
        builder.arms_held = false;
    }

    /// How far out each builder's arms are that has them out at all, as a share in thousandths,
    /// sorted by `SimId`. Drawing only.
    pub fn builder_arms(&self) -> Vec<(SimId, u16)> {
        self.builders
            .iter()
            .filter_map(|&(id, entity)| {
                let builder = self.ecs.get::<&Builder>(entity).ok()?;
                (builder.arms > 0).then(|| (id, (u32::from(builder.arms) * 1_000 / u32::from(builder.arm_ticks.max(1))) as u16))
            })
            .collect()
    }

    pub(super) fn step_builder(&mut self, id: SimId, entity: hecs::Entity, power_by_target: &mut BTreeMap<(SimId, WorkKind), Fp>) {
        // Upgrading takes all of its build power, and its other work waits, as does a teleport.
        if self.is_busy_in_place(entity) {
            return;
        }
        let (task, power, range) = {
            let builder = self.ecs.get::<&Builder>(entity).expect("builder list only holds builders");
            let Some(&task) = builder.tasks.first() else {
                return;
            };
            (task, builder.power, builder.range)
        };
        // Its way to this task turned out to be cut off, so the task cannot be done.
        if !matches!(task, BuildTask::Walk { .. }) && self.unreachable.binary_search(&id).is_ok() {
            self.give_up_task(entity);
            return;
        }
        if let BuildTask::Walk { order, started } = task {
            let idle = self.ecs.get::<&Order>(entity).expect("units have orders").kind == OrderKind::Idle;
            if idle {
                let mut builder = self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders");
                if started {
                    builder.tasks.remove(0);
                } else {
                    builder.tasks[0] = BuildTask::Walk { order, started: true };
                    drop(builder);
                    if !self.start_queued_order(id, order) {
                        // An attack on something already gone: on to the next task.
                        self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders").tasks.remove(0);
                    }
                }
            }
            return;
        }
        let here = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
        let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;

        match self.look_at_task(task, entity, here, team, range) {
            TaskStep::Done => {
                let mut builder = self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders");
                builder.tasks.remove(0);
                builder.post = None;
                drop(builder);
                self.set_order(id, Order::IDLE);
            }
            TaskStep::Work { target, kind } => {
                self.halt(id, entity);
                if !self.reach_out_arms(entity) {
                    return;
                }
                *power_by_target.entry((target, kind)).or_insert(Fp::ZERO) += power;
                self.work_sources.push((target, kind, id, power));
                self.work_links.push(WorkLink { builder: id, target, reclaim: false });
            }
            TaskStep::Reclaim { target, entity: wreck_entity } => {
                self.halt(id, entity);
                if !self.reach_out_arms(entity) {
                    return;
                }
                self.work_links.push(WorkLink { builder: id, target, reclaim: true });
                let per_tick = |rate: i64| fp_to_res(power) * rate / TICKS_PER_SECOND;
                let mut wreck = self.ecs.get::<&mut Wreck>(wreck_entity).expect("task checked the wreck");
                let mass = per_tick(RECLAIM_MASS_PER_POWER).min(wreck.mass);
                let energy = per_tick(RECLAIM_ENERGY_PER_POWER).min(wreck.energy);
                wreck.mass -= mass;
                wreck.energy -= energy;
                let finished = wreck.mass <= Res::ZERO && wreck.energy <= Res::ZERO;
                drop(wreck);
                self.bring_in_reclaim(entity, mass, energy);
                if finished {
                    self.ecs.despawn(wreck_entity).expect("task checked the wreck");
                    self.wrecks.retain(|wreck| wreck.0 != target);
                    self.settling_wrecks.retain(|wreck| wreck.0 != target);
                }
            }
            TaskStep::Salvage { target, entity: salvaged } => {
                self.halt(id, entity);
                if !self.reach_out_arms(entity) {
                    return;
                }
                self.work_links.push(WorkLink { builder: id, target, reclaim: true });
                let (mass, energy) = self.salvage(target, salvaged, power);
                self.bring_in_reclaim(entity, mass, energy);
            }
            TaskStep::MoveTo(goal) => {
                // A field workshop cannot go to work out of its reach, so it lets it go.
                if self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.is_structure) {
                    self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders").tasks.remove(0);
                    return;
                }
                // Round a structure, to a post of its own in the ring of those helping it.
                let (current, held) = {
                    let builder = self.ecs.get::<&Builder>(entity).expect("builder list only holds builders");
                    (builder.tasks.first().copied(), builder.post)
                };
                let target = current.and_then(post_target);
                let idle = self.ecs.get::<&Order>(entity).expect("units have orders").kind == OrderKind::Idle;
                // Its walk there ended short of the post: something stands on it or in the way. It
                // works from where it is if it reaches, or goes closer. Sent to the same post again,
                // engineers stood beside what they were to build, walking on the spot, for the rest
                // of a match (2026-12-29).
                if let Some((_, post)) = held.filter(|&(held, _)| idle && Some(held) == target) {
                    let stats = *self.ecs.get::<&UnitStats>(entity).expect("units have stats");
                    let target_radius = target.and_then(|target| self.find_unit(target)).map_or(Fp::ZERO, |(_, target)| self.ground_radius(target));
                    if self.within(here, goal, range + target_radius) || self.within(here, post, stats.radius * 6) {
                        self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders").post = target.map(|target| (target, here));
                    } else {
                        self.assign_route(&[id], OrderKind::Move, goal, None);
                    }
                    return;
                }
                let post = target.and_then(|target| self.claim_post(id, entity, target, here));
                // Its time for the walk is for all of it, minutes from across the map: with a few
                // steps left, it has only as long as those take.
                if let Some(post) = post.filter(|_| !idle) {
                    let near = self.ecs.get::<&UnitStats>(entity).expect("units have stats").radius * 6;
                    if self.within(here, post, near) {
                        let mut order = self.ecs.get::<&mut Order>(entity).expect("units have orders");
                        order.slot_ticks = order.slot_ticks.min(POST_PATIENCE_TICKS);
                    }
                }
                // As near its work as it can walk, and out of reach of it still, as a naval factory
                // far from the shore is for an engineer on land: it lets it go. It was given the
                // same walk again on every tick (2026-12-31).
                if idle && post.is_none() && self.can_walk_no_nearer(entity, here, goal) {
                    self.give_up_task(entity);
                    return;
                }
                if idle {
                    match post {
                        Some(post) => self.send_to_post(id, entity, post),
                        None => self.assign_route(&[id], OrderKind::Move, goal, None),
                    }
                }
            }
            TaskStep::Wait => self.halt(id, entity),
        }
    }

    /// How far from its middle the ground a unit takes up reaches: its radius, or, while it is being
    /// raised in the field, its site's (`Blueprint::site_radius`).
    fn ground_radius(&self, entity: hecs::Entity) -> Fp {
        let radius = self.ecs.get::<&UnitStats>(entity).expect("units have stats").radius;
        match self.ecs.get::<&Blueprinted>(entity) {
            Ok(blueprint) if self.ecs.get::<&Construction>(entity).is_ok() => radius.max(self.blueprints.get(blueprint.0).site_radius()),
            _ => radius,
        }
    }

    /// Adds what a builder reclaimed this tick to its player's income.
    fn bring_in_reclaim(&mut self, builder: hecs::Entity, mass: Res, energy: Res) {
        let owner = self.owner_of(builder);
        let economy = &mut self.economies[owner.index()];
        economy.mass_reclaimed += mass;
        economy.energy_reclaimed += energy;
        economy.mass_reclaimed_total += mass;
        economy.energy_reclaimed_total += energy;
    }

    /// Whether a builder is where it works on `target` from: at its post round it, if it has one
    /// there (`Builder::post`), even beyond its build range; or else within `reach` of it.
    fn reaches(&self, entity: hecs::Entity, target: SimId, here: Vec2Fp, target_position: Vec2Fp, reach: Fp) -> bool {
        match self.ecs.get::<&Builder>(entity).ok().and_then(|builder| builder.post) {
            Some((held, post)) if held == target => {
                // Near enough its spot, as a unit rolling out of a factory may nudge it off.
                let radius = self.ecs.get::<&UnitStats>(entity).expect("units have stats").radius;
                self.within(here, post, radius * 2)
            }
            _ => self.within(here, target_position, reach),
        }
    }

    /// A builder's post round the structure `target`, which it claims now if it has none there:
    /// on the innermost ring round the structure with a spot free, the free spot nearest to it.
    /// A spot is free if no other builder on the structure has a post, or stands, where the two
    /// would touch, and it is open ground for the builder, clear of structures. The rings start
    /// clear of the structure's corners and are three builder's radii apart, with its spots as
    /// far apart round each, as in a rally grid, so that a crowd packs round in a formation and each
    /// stops dead at its own spot. `None` for a target that is not a structure, which may move.
    fn claim_post(&mut self, id: SimId, entity: hecs::Entity, target: SimId, here: Vec2Fp) -> Option<Vec2Fp> {
        if let Some((held, post)) = self.ecs.get::<&Builder>(entity).ok().and_then(|builder| builder.post) {
            if held == target {
                return Some(post);
            }
        }
        let (_, target_entity) = self.find_unit(target)?;
        let target_stats = *self.ecs.get::<&UnitStats>(target_entity).ok()?;
        if !target_stats.is_structure {
            return None;
        }
        let center = self.ecs.get::<&Position>(target_entity).ok()?.0.xy();
        let stats = *self.ecs.get::<&UnitStats>(entity).expect("units have stats");
        let radius = stats.radius;
        // Where the others on this structure are, or are going.
        let mut taken: Vec<(Vec2Fp, Fp)> = Vec::new();
        for &(other_id, other_entity) in &self.builders {
            if other_id == id {
                continue;
            }
            let Ok(other) = self.ecs.get::<&Builder>(other_entity) else { continue };
            // Its first builder among them, which has no post, and stands where it began.
            let begins = matches!(other.tasks.first(), Some(BuildTask::Build { site: Some(site), .. }) if *site == target);
            if !begins && other.tasks.first().copied().and_then(post_target) != Some(target) {
                continue;
            }
            let other_radius = self.ecs.get::<&UnitStats>(other_entity).map_or(Fp::ZERO, |stats| stats.radius);
            let spot = match other.post {
                Some((held, post)) if held == target => post,
                _ => self.ecs.get::<&Position>(other_entity).expect("units have positions").0.xy(),
            };
            taken.push((spot, other_radius));
        }
        let spacing = radius * 3;
        // Clear of the square footprint's corners, at the structure's radius times the square
        // root of two.
        let first = target_stats.radius * Fp::from_bits(5_796) + radius * 3 / 2;
        let cells = self.terrain.cells_per_side() as i32;
        let open = |world: &Self, spot: Vec2Fp| -> bool {
            [(-1, -1), (1, -1), (-1, 1), (1, 1), (0, 0)].iter().all(|&(dx, dy)| {
                let corner = Vec2Fp::new(spot.x + radius * dx, spot.y + radius * dy);
                let (cx, cy) = ((corner.x / fp_int(TERRAIN_CELL_UNITS)).to_num::<i32>(), (corner.y / fp_int(TERRAIN_CELL_UNITS)).to_num::<i32>());
                corner.x >= Fp::ZERO
                    && corner.y >= Fp::ZERO
                    && cx < cells
                    && cy < cells
                    && !world.occupancy.contains_key(&world.cell_index(cx as u32, cy as u32))
                    && world.terrain.passable_for(stats.move_class, corner)
            })
        };
        for ring in 0..POST_RINGS {
            let distance = first + spacing * ring as i32;
            // As many spots as fit round, a builder's width apart; every other ring half a step
            // round, so that the rings nest.
            // An even number, so that each spot has one straight across the structure from it,
            // and two sides playing a map turned half round get their posts turned with it.
            let count = ((distance / spacing * 6_283 / 1_000).to_num::<u32>() & !1).max(2);
            let best = (0..count)
                .filter_map(|index| {
                    let tenths = ((2 * index + ring % 2) * 1_800 / count) % 3_600;
                    // Scaled before the signs go on, so that a spot and the one across from it
                    // are exactly opposite.
                    let (cos, sin) = cos_sin_tenths_of_degree(tenths % 900);
                    let (along, across) = (distance * cos, distance * sin);
                    let (x, y) = match tenths / 900 {
                        0 => (along, across),
                        1 => (-across, along),
                        2 => (-along, -across),
                        _ => (across, -along),
                    };
                    let spot = Vec2Fp::new(center.x + x, center.y + y);
                    let free = taken.iter().all(|&(other, other_radius)| !self.within(spot, other, radius + other_radius));
                    // Of two spots as near, the one round to the left of the builder as seen
                    // from the structure, which holds with the map turned half round.
                    let (from_center, to_spot) = (here - center, spot - center);
                    let right = (i64::from(from_center.x.to_bits()) * i64::from(to_spot.y.to_bits()) - i64::from(from_center.y.to_bits()) * i64::from(to_spot.x.to_bits())) < 0;
                    (free && open(self, spot)).then(|| (spot.distance_squared(&here), right, spot))
                })
                .min_by_key(|&(distance, right, _)| (distance, right));
            if let Some((_, _, spot)) = best {
                self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders").post = Some((target, spot));
                return Some(spot);
            }
        }
        None
    }

    /// Whether a unit stands where its way to `goal`, on ground it cannot walk on, would end.
    fn can_walk_no_nearer(&mut self, entity: hecs::Entity, here: Vec2Fp, goal: Vec2Fp) -> bool {
        let (class, radius) = {
            let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
            (stats.move_class, stats.radius)
        };
        if self.terrain.passable_for(class, goal) {
            return false;
        }
        let clearance = super::super::flowfield::clearance_for_radius(radius);
        let goal = self.goal_outside_pockets(class, clearance, here, goal);
        let end = self.flow_field.nearest_fit(class, clearance, &self.terrain, goal);
        end.is_some_and(|end| self.terrain.unit_cell_of(end) == self.terrain.unit_cell_of(here))
    }

    /// Drops a builder's first task, which it cannot get to. A wreck is remembered, or one it found
    /// for itself would be the nearest again at its next look.
    fn give_up_task(&mut self, entity: hecs::Entity) {
        let mut builder = self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders");
        if let BuildTask::Reclaim { target } = builder.tasks.remove(0) {
            if !builder.cut_off.contains(&target) {
                builder.cut_off.push(target);
            }
        }
    }

    fn halt(&mut self, id: SimId, entity: hecs::Entity) {
        if self.ecs.get::<&Order>(entity).expect("units have orders").kind != OrderKind::Idle {
            self.set_order(id, Order::IDLE);
        }
    }

    fn look_at_task(&mut self, task: BuildTask, entity: hecs::Entity, here: Vec2Fp, team: Team, range: Fp) -> TaskStep {
        match task {
            BuildTask::Build { blueprint, cell_x, cell_y, site } => {
                let size = u32::from(self.blueprints.get(blueprint).footprint);
                let center = cell_center(cell_x, cell_y, size);
                let reach = range + self.blueprints.get(blueprint).site_radius();
                if !self.within(here, center, reach) {
                    return TaskStep::MoveTo(center);
                }
                if let Some(site) = site {
                    return match self.find_unit(site) {
                        Some((_, site_entity)) if self.ecs.get::<&Construction>(site_entity).is_ok() => {
                            TaskStep::Work { target: site, kind: WorkKind::Construct }
                        }
                        _ => TaskStep::Done,
                    };
                }
                // Join a site another builder already started here, or start a new one.
                let cell = self.cell_index(cell_x, cell_y);
                // What the structure would touch is reclaimed first (the design owner, 2026-12-31),
                // from where the builder stands to build, which reaches all of the ground.
                if !self.occupancy.contains_key(&cell) && self.support_allowed(team, blueprint) {
                    if let Some((target, wreck)) = self.wreck_in_the_way(blueprint, cell_x, cell_y, here) {
                        return TaskStep::Reclaim { target, entity: wreck };
                    }
                }
                let found = match self.occupancy.get(&cell).copied() {
                    Some(occupant) => {
                        let (_, occupant_entity) = self.find_unit(occupant).expect("occupancy only holds live units");
                        // As the data names it: the site is its player's faction's copy. Compared
                        // with the copy, only the first of a group told to raise a T4 unit worked on
                        // it, for every faction with a tempo of its own.
                        let joinable = self.ecs.get::<&Construction>(occupant_entity).is_ok()
                            && self.ecs.get::<&Blueprinted>(occupant_entity).is_ok_and(|unit| self.blueprints.base(unit.0) == self.blueprints.base(blueprint))
                            && self.ecs.get::<&UnitStats>(occupant_entity).is_ok_and(|stats| stats.team == team);
                        joinable.then_some(occupant)
                    }
                    // A support factory whose headquarters is gone by now is not started.
                    None if !self.support_allowed(team, blueprint) => None,
                    None => self.spawn_site_for(blueprint, self.owner_of(entity), cell_x, cell_y),
                };
                let Some(found) = found else {
                    return TaskStep::Done;
                };
                let mut builder = self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders");
                builder.tasks[0] = BuildTask::Build { blueprint, cell_x, cell_y, site: Some(found) };
                TaskStep::Wait
            }
            BuildTask::Assist { target } => {
                let Some((_, target_entity)) = self.find_unit(target) else {
                    return TaskStep::Done;
                };
                // A factory captured away from its team is not helped by its old one: engineers
                // left assisting it went on building the enemy's army.
                if self.ecs.get::<&UnitStats>(target_entity).expect("units have stats").team != team {
                    return TaskStep::Done;
                }
                // Helping a factory, a silo or a builder never ends of itself, so with orders waiting
                // behind it, it ends here: they would never be reached. What is being built,
                // upgraded or enhanced is finished first.
                let ends = self.ecs.get::<&Construction>(target_entity).is_ok() || self.ecs.get::<&Upgrading>(target_entity).is_ok() || self.ecs.get::<&super::super::components::Enhancing>(target_entity).is_ok();
                if !ends && self.ecs.get::<&Builder>(entity).is_ok_and(|builder| builder.tasks.len() > 1) {
                    return TaskStep::Done;
                }
                let target_position = self.ecs.get::<&Position>(target_entity).expect("units have positions").0.xy();
                let target_radius = self.ground_radius(target_entity);
                if !self.reaches(entity, target, here, target_position, range + target_radius) {
                    return TaskStep::MoveTo(target_position);
                }
                if self.ecs.get::<&Construction>(target_entity).is_ok() {
                    return TaskStep::Work { target, kind: WorkKind::Construct };
                }
                if self.ecs.get::<&Upgrading>(target_entity).is_ok() {
                    return TaskStep::Work { target, kind: WorkKind::Upgrade };
                }
                if self.ecs.get::<&super::super::components::Enhancing>(target_entity).is_ok() {
                    return TaskStep::Work { target, kind: WorkKind::Enhance };
                }
                if let Ok(factory) = self.ecs.get::<&Factory>(target_entity) {
                    return if factory.queue.is_empty() {
                        TaskStep::Wait
                    } else {
                        TaskStep::Work { target, kind: WorkKind::FactoryItem }
                    };
                }
                // Helping a silo builds its missiles faster, while it has any to build.
                if let Ok(queue) = self.ecs.get::<&MissileQueue>(target_entity) {
                    return if queue.wants() { TaskStep::Work { target, kind: WorkKind::Missile } } else { TaskStep::Wait };
                }
                // Assisting a builder means working on whatever it is working on.
                if let Ok(other) = self.ecs.get::<&Builder>(target_entity) {
                    if let Some(BuildTask::Build { site: Some(site), .. }) = other.tasks.first() {
                        return TaskStep::Work { target: *site, kind: WorkKind::Construct };
                    }
                    // Or clearing the ground for, once it is there.
                    if let Some(&BuildTask::Build { blueprint, cell_x, cell_y, site: None }) = other.tasks.first() {
                        let center = cell_center(cell_x, cell_y, u32::from(self.blueprints.get(blueprint).footprint));
                        if self.within(target_position, center, other.range + self.blueprints.get(blueprint).site_radius()) {
                            if let Some((target, wreck)) = self.wreck_in_the_way(blueprint, cell_x, cell_y, target_position) {
                                return TaskStep::Reclaim { target, entity: wreck };
                            }
                        }
                    }
                    return TaskStep::Wait;
                }
                TaskStep::Done
            }
            BuildTask::Repair { target } => {
                let Some((_, target_entity)) = self.find_unit(target) else {
                    return TaskStep::Done;
                };
                let target_position = self.ecs.get::<&Position>(target_entity).expect("units have positions").0.xy();
                let target_radius = self.ground_radius(target_entity);
                if !self.reaches(entity, target, here, target_position, range + target_radius) {
                    return TaskStep::MoveTo(target_position);
                }
                let health = *self.ecs.get::<&Health>(target_entity).expect("units have health");
                // A unit captured away from its team is not repaired by its old one.
                let theirs = self.ecs.get::<&UnitStats>(target_entity).expect("units have stats").team != team;
                if health.current >= health.max || theirs {
                    return TaskStep::Done;
                }
                TaskStep::Work { target, kind: WorkKind::Repair }
            }
            BuildTask::Finish { target, job } => {
                let Some((_, target_entity)) = self.find_unit(target) else {
                    return TaskStep::Done;
                };
                // A unit captured away from its team is not helped by its old one.
                if self.ecs.get::<&UnitStats>(target_entity).expect("units have stats").team != team {
                    return TaskStep::Done;
                }
                let target_position = self.ecs.get::<&Position>(target_entity).expect("units have positions").0.xy();
                let target_radius = self.ground_radius(target_entity);
                if !self.reaches(entity, target, here, target_position, range + target_radius) {
                    return TaskStep::MoveTo(target_position);
                }
                let set_job = |world: &mut Self, task: BuildTask| {
                    world.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders").tasks[0] = task;
                };
                let kind = if self.ecs.get::<&Construction>(target_entity).is_ok() {
                    Some(WorkKind::Construct)
                } else if self.ecs.get::<&Upgrading>(target_entity).is_ok() {
                    Some(WorkKind::Upgrade)
                } else if self.ecs.get::<&super::super::components::Enhancing>(target_entity).is_ok() {
                    Some(WorkKind::Enhance)
                } else {
                    None
                };
                if let Some(kind) = kind {
                    set_job(self, BuildTask::Finish { target, job: FinishJob::Work });
                    return TaskStep::Work { target, kind };
                }
                // What it was making is made.
                if job == FinishJob::Work {
                    return TaskStep::Done;
                }
                // Damaged, it is mended to full health, and that is all.
                let health = *self.ecs.get::<&Health>(target_entity).expect("units have health");
                if health.current < health.max {
                    set_job(self, BuildTask::Repair { target });
                    return TaskStep::Work { target, kind: WorkKind::Repair };
                }
                // A factory's item in production, until it is finished and the next one starts.
                let factory = self.ecs.get::<&Factory>(target_entity).ok().map(|factory| (factory.queue.is_empty(), factory.progress.to_bits()));
                if let Some((empty, progress)) = factory {
                    let finished = match job {
                        FinishJob::Item { progress: seen } => progress < seen,
                        FinishJob::Unseen | FinishJob::Work => false,
                    };
                    if empty || finished {
                        return TaskStep::Done;
                    }
                    set_job(self, BuildTask::Finish { target, job: FinishJob::Item { progress } });
                    return TaskStep::Work { target, kind: WorkKind::FactoryItem };
                }
                // A builder's site, the one it is on now, and not the ones it goes on to.
                let site = self.ecs.get::<&Builder>(target_entity).ok().and_then(|other| match other.tasks.first() {
                    Some(BuildTask::Build { site: Some(site), .. }) => Some(*site),
                    _ => None,
                });
                if let Some(site) = site {
                    set_job(self, BuildTask::Finish { target: site, job: FinishJob::Unseen });
                    return TaskStep::Wait;
                }
                TaskStep::Done
            }
            BuildTask::Capture { target } => {
                let Some((_, target_entity)) = self.find_unit(target) else {
                    return TaskStep::Done;
                };
                if !self.capturable(target_entity, team) {
                    return TaskStep::Done;
                }
                let target_position = self.ecs.get::<&Position>(target_entity).expect("units have positions").0.xy();
                let target_radius = self.ground_radius(target_entity);
                if !self.reaches(entity, target, here, target_position, range + target_radius) {
                    return TaskStep::MoveTo(target_position);
                }
                TaskStep::Work { target, kind: WorkKind::Capture }
            }
            BuildTask::Walk { .. } => unreachable!("walks are handled before looking at a task"),
            BuildTask::Reclaim { target } => {
                if let Some((_, target_entity)) = self.find_unit(target) {
                    if target_entity == entity || !self.salvageable(target_entity, self.owner_of(entity)) {
                        return TaskStep::Done;
                    }
                    let target_position = self.ecs.get::<&Position>(target_entity).expect("units have positions").0.xy();
                    let target_radius = self.ecs.get::<&UnitStats>(target_entity).expect("units have stats").radius;
                    if !self.reaches(entity, target, here, target_position, range + target_radius) {
                        return TaskStep::MoveTo(target_position);
                    }
                    // An aircraft is out of reach until it lands, and one that another builder
                    // finished with this tick is gone by the next.
                    let flying = self.ecs.get::<&Flight>(target_entity).is_ok_and(|flight| flight.altitude > Fp::ZERO);
                    if flying || self.taken_apart.contains(&target) {
                        return TaskStep::Wait;
                    }
                    return TaskStep::Salvage { target, entity: target_entity };
                }
                let Ok(index) = self.wrecks.binary_search_by_key(&target, |wreck| wreck.0) else {
                    return TaskStep::Done;
                };
                let wreck_entity = self.wrecks[index].1;
                let wreck = *self.ecs.get::<&Wreck>(wreck_entity).expect("wreck list only holds wrecks");
                // Reach is measured across the ground, so a wreck on the sea floor, or sinking to
                // it, is reclaimed as readily by a builder floating on the water over it as by
                // one walking the seabed beside it.
                if !self.within(here, wreck.position, range + wreck.radius) {
                    return TaskStep::MoveTo(wreck.position);
                }
                // Debris still falling through the air is out of reach until it comes down.
                if self.wreck_in_the_air(wreck_entity) {
                    return TaskStep::Wait;
                }
                TaskStep::Reclaim { target, entity: wreck_entity }
            }
        }
    }

    /// Sends idle patrollers to their next waypoint. Idle engineers look for work first.
    pub(super) fn step_patrols(&mut self) {
        for index in 0..self.patrols.len() {
            let (id, entity) = self.patrols[index];
            let is_idle = self.ecs.get::<&Order>(entity).expect("units have orders").kind == OrderKind::Idle;
            // An aircraft gone to refuel comes back to its patrol once it is done.
            if self.ecs.get::<&Flight>(entity).is_ok_and(|flight| flight.refit.is_some()) {
                continue;
            }
            let tasks = self.ecs.get::<&Builder>(entity).map_or(0, |builder| builder.tasks.len());
            let is_builder = self.ecs.get::<&Builder>(entity).is_ok();
            if tasks > 0 {
                continue;
            }
            let phase = self.ecs.get::<&UnitStats>(entity).map_or(0, |stats| stats.phase);
            // One after an intruder finishes with it before it looks for work.
            let attacking = self.ecs.get::<&Combat>(entity).is_ok_and(|combat| combat.forced_target.is_some() || combat.target.is_some());
            if is_builder && !attacking && phase.wrapping_add(self.current_tick).is_multiple_of(PATROL_SEARCH_INTERVAL) {
                if let Some(task) = self.find_patrol_work(entity) {
                    self.set_order(id, Order::IDLE);
                    self.ecs.get::<&mut Builder>(entity).expect("just checked").tasks.push(task);
                    continue;
                }
            }
            // A queued patrol waits for the moves ahead of it.
            if !is_idle || self.ecs.get::<&OrderQueue>(entity).is_ok_and(|queue| !queue.0.is_empty()) {
                continue;
            }
            let mut patrol = self.ecs.get::<&mut Patrol>(entity).expect("patrol list only holds patrols");
            let goal = patrol.points[patrol.next as usize];
            patrol.next = (patrol.next + 1) % patrol.points.len() as u32;
            drop(patrol);
            // Each leg is an attack-move: an enemy that comes within range is fought, and chased
            // until it is destroyed or out of sight, and then the unit goes on to the point it was
            // heading for (the design owner, 2026-11-28). An unarmed builder only walks.
            let armed = self.ecs.get::<&Combat>(entity).is_ok_and(|combat| combat.range > Fp::ZERO);
            let kind = if is_builder && !armed { OrderKind::Move } else { OrderKind::AttackMove };
            self.assign_route(&[id], kind, goal, None);
        }
    }

    /// Unarmed builders on an attack-move reclaim what they come across, as armed units fight it
    /// (the design owner, 2026-12-31): the nearest wreck, tree or rock within the reach a patrol
    /// looks in, then the next, and then they go on to where they were sent. In a formation they
    /// keep their places, as the rest would stop to wait for them.
    pub(super) fn step_attack_move_reclaims(&mut self) {
        if self.wrecks.is_empty() {
            return;
        }
        for index in 0..self.builders.len() {
            let (id, entity) = self.builders[index];
            let order = *self.ecs.get::<&Order>(entity).expect("units have orders");
            let first = self.ecs.get::<&Builder>(entity).expect("builder list only holds builders").tasks.first().copied();
            // Under way, or next, as it is between one wreck and another: then it looks at once,
            // before it sets off.
            let (walk, under_way) = match first {
                None | Some(BuildTask::Walk { started: true, .. }) => (order, true),
                Some(BuildTask::Walk { order: next, started: false }) if order.kind == OrderKind::Idle => (next, false),
                _ => continue,
            };
            if walk.kind != OrderKind::AttackMove || self.formations.contains_key(&walk.route) || self.is_busy_in_place(entity) {
                continue;
            }
            let phase = self.ecs.get::<&UnitStats>(entity).expect("units have stats").phase;
            if under_way && !phase.wrapping_add(self.current_tick).is_multiple_of(PATROL_SEARCH_INTERVAL) {
                continue;
            }
            if self.ecs.get::<&Combat>(entity).is_ok_and(|combat| combat.range > Fp::ZERO) {
                continue;
            }
            let Some(target) = self.nearest_wreck(entity) else { continue };
            if under_way {
                // The walk waits behind the wreck, and holds its route as it does.
                self.flow_field.retain(walk.route);
                self.set_order(id, Order::IDLE);
            }
            let mut builder = self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders");
            let waiting = BuildTask::Walk { order: Order { direct: false, ..walk }, started: false };
            match builder.tasks.first_mut() {
                Some(task) => *task = waiting,
                None => builder.tasks.push(waiting),
            }
            builder.tasks.insert(0, BuildTask::Reclaim { target });
        }
    }

    /// The factories a factory helps, nearest first: the one it was told to, the one that one
    /// helps, and so on, so that helping a helper helps what it helps. It ends at a factory that
    /// is gone, or no longer its team's, and where factories helping each other come round again.
    pub(in crate::sim) fn helped_factories(&self, entity: hecs::Entity) -> Vec<hecs::Entity> {
        let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;
        let next = |entity: hecs::Entity| self.ecs.get::<&Factory>(entity).ok().and_then(|factory| factory.assisting);
        let mut chain = Vec::new();
        let mut at = entity;
        while let Some(helped) = next(at).and_then(|helped| self.factory_entity(helped)) {
            if helped == entity || chain.contains(&helped) || !self.ecs.get::<&UnitStats>(helped).is_ok_and(|stats| stats.team == team) {
                break;
            }
            chain.push(helped);
            at = helped;
        }
        chain
    }

    /// Each factory helping another, with nothing of its own to build, takes the next item that
    /// one has not started and can build it itself, onto its own queue, in `SimId` order: off
    /// the other's queue, or, if that one repeats, to the back of it, so that its cycle goes on.
    /// Where that one has nothing for it, it looks to the one that one helps, and so on
    /// (`helped_factories`). One whose factory is gone, or no longer its team's, stops helping.
    pub(super) fn step_factory_assists(&mut self) {
        for index in 0..self.factories.len() {
            let (_, entity) = self.factories[index];
            if !self.ecs.get::<&Factory>(entity).is_ok_and(|factory| factory.assisting.is_some() && factory.queue.is_empty()) {
                continue;
            }
            if self.ecs.get::<&Construction>(entity).is_ok() || self.ecs.get::<&Paused>(entity).is_ok() {
                continue;
            }
            let chain = self.helped_factories(entity);
            if chain.is_empty() {
                self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories").assisting = None;
                continue;
            }
            let builds = self.ecs.get::<&Blueprinted>(entity).map(|unit| self.blueprints.get(unit.0).builds.clone()).unwrap_or_default();
            let taken = chain.into_iter().find_map(|other| self.item_to_share(other, entity, &builds).map(|at| (other, at)));
            let Some((other, at)) = taken else { continue };
            let item = {
                let mut factory = self.ecs.get::<&mut Factory>(other).expect("the chain only holds factories");
                let item = factory.queue.remove(at);
                if factory.repeat {
                    factory.queue.push(item);
                }
                item
            };
            self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories").queue.push(item);
        }
    }

    /// Where in `other`'s queue the next item is that `helper`, which can make `builds`, may take.
    fn item_to_share(&self, other: hecs::Entity, helper: hecs::Entity, builds: &[BlueprintId]) -> Option<usize> {
        let factory = self.ecs.get::<&Factory>(other).expect("the chain only holds factories");
        // What it is building already stays with it. So does the only item of one that can get on
        // with it: a helper that has just taken an item would lose it to its own helpers, and
        // factories helping each other would pass it round.
        let works = self.ecs.get::<&Construction>(other).is_err() && self.ecs.get::<&Paused>(other).is_err();
        let last_one = factory.queue.len() == 1 && !factory.repeat && works;
        let first = usize::from(factory.progress > Res::ZERO || last_one);
        (first..factory.queue.len()).find(|&at| {
            let item = factory.queue[at];
            builds.contains(&item) && !self.blueprints.get(item).is_factory_upgrade() && self.factory_may_build(helper, item)
        })
    }

    /// Engineering stations look for work within their reach every so often while they have
    /// none, and give up assisting a factory once it has nothing left to make.
    pub(super) fn step_stations(&mut self) {
        for index in 0..self.builders.len() {
            let (_, entity) = self.builders[index];
            let Ok(stats) = self.ecs.get::<&UnitStats>(entity).map(|stats| *stats) else {
                continue;
            };
            if !stats.is_structure || self.ecs.get::<&Construction>(entity).is_ok() || self.ecs.get::<&Paused>(entity).is_ok() {
                continue;
            }
            if !stats.phase.wrapping_add(self.current_tick).is_multiple_of(PATROL_SEARCH_INTERVAL) {
                continue;
            }
            let current = self.ecs.get::<&Builder>(entity).ok().and_then(|builder| builder.tasks.first().copied());
            if let Some(BuildTask::Assist { target }) = current {
                let idle_factory = self.find_unit(target).is_some_and(|(_, target)| {
                    self.ecs.get::<&Factory>(target).is_ok_and(|factory| factory.queue.is_empty()) || self.ecs.get::<&Paused>(target).is_ok()
                });
                if idle_factory {
                    self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders").tasks.clear();
                }
            }
            let has_work = self.ecs.get::<&Builder>(entity).is_ok_and(|builder| !builder.tasks.is_empty());
            if !has_work {
                if let Some(task) = self.find_station_work(entity) {
                    self.ecs.get::<&mut Builder>(entity).expect("builder list only holds builders").tasks.push(task);
                }
            }
        }
    }

    /// What a field workshop helps with: the nearest friendly construction site, factory
    /// at work, or upgrade within its reach, or failing that, the nearest damaged friend. Ties go
    /// to the lowest id.
    fn find_station_work(&self, entity: hecs::Entity) -> Option<BuildTask> {
        let here = self.ecs.get::<&Position>(entity).ok()?.0.xy();
        let team = self.ecs.get::<&UnitStats>(entity).ok()?.team;
        let range = self.ecs.get::<&Builder>(entity).ok()?.range;
        let mut best_build: Option<(FpWide, SimId, BuildTask)> = None;
        let mut best_repair: Option<(FpWide, SimId, BuildTask)> = None;
        let mut consider = |other: &GridEntry| {
            if other.entity == entity {
                return;
            }
            let position = Vec2Fp::new(Fp::from_bits(other.x), Fp::from_bits(other.y));
            let reach = range + Fp::from_bits(other.radius);
            let distance = here.distance_squared(&position);
            if distance > wide_mul(reach, reach) {
                return;
            }
            let paused = self.ecs.get::<&Paused>(other.entity).is_ok();
            let building = !paused
                && (self.ecs.get::<&Construction>(other.entity).is_ok()
                    || self.ecs.get::<&Upgrading>(other.entity).is_ok()
                    || self.ecs.get::<&Factory>(other.entity).is_ok_and(|factory| !factory.queue.is_empty()));
            let damaged = self.ecs.get::<&Health>(other.entity).is_ok_and(|health| health.current < health.max) && self.ecs.get::<&Construction>(other.entity).is_err();
            let better = |best: &Option<(FpWide, SimId, BuildTask)>| best.as_ref().is_none_or(|&(closest, id, _)| (distance, other.id) < (closest, id));
            if building && better(&best_build) {
                best_build = Some((distance, other.id, BuildTask::Assist { target: other.id }));
            } else if damaged && better(&best_repair) {
                best_repair = Some((distance, other.id, BuildTask::Repair { target: other.id }));
            }
        };
        let (x, y) = (here.x.to_bits(), here.y.to_bits());
        let search = range + Fp::from_bits(self.max_structure_radius().max(self.max_mobile_radius()));
        self.spatial_grid.for_each_candidate(Some(team), Layer::Structure, x, y, search.to_bits(), &mut consider);
        self.spatial_grid.for_each_candidate(Some(team), Layer::Mobile, x, y, search.to_bits(), &mut consider);
        best_build.or(best_repair).map(|(_, _, task)| task)
    }

    /// The nearest wreck, tree or rock to a builder, of those within the reach it looks for work
    /// in and that it has not found itself cut off from. Ties go to the lowest id.
    fn nearest_wreck(&self, entity: hecs::Entity) -> Option<SimId> {
        let here = self.ecs.get::<&Position>(entity).ok()?.0.xy();
        let builder = self.ecs.get::<&Builder>(entity).ok()?;
        let radius = fp_int(PATROL_SEARCH_RADIUS_UNITS);
        let limit = wide_mul(radius, radius);
        let mut best = None;
        for &(id, wreck_entity) in &self.wrecks {
            let distance = here.distance_squared(&self.ecs.get::<&Wreck>(wreck_entity).ok()?.position);
            if distance <= limit && best.is_none_or(|(closest, _)| distance < closest) && !self.wreck_in_the_air(wreck_entity) && !builder.cut_off.contains(&id) {
                best = Some((distance, id));
            }
        }
        best.map(|(_, id)| id)
    }

    /// The nearest wreck, construction site, or damaged friend. Ties go to the lowest id.
    fn find_patrol_work(&self, entity: hecs::Entity) -> Option<BuildTask> {
        let here = self.ecs.get::<&Position>(entity).ok()?.0.xy();
        let team = self.ecs.get::<&UnitStats>(entity).ok()?.team;
        let radius = fp_int(PATROL_SEARCH_RADIUS_UNITS);
        let limit = wide_mul(radius, radius);
        if let Some(target) = self.nearest_wreck(entity) {
            return Some(BuildTask::Reclaim { target });
        }
        let mut best = None;
        let mut consider = |other: &GridEntry| {
            let position = Vec2Fp::new(Fp::from_bits(other.x), Fp::from_bits(other.y));
            let distance = here.distance_squared(&position);
            if distance > limit || other.entity == entity {
                return;
            }
            let needs_work = self.ecs.get::<&Construction>(other.entity).is_ok();
            let damaged = self.ecs.get::<&Health>(other.entity).is_ok_and(|health| health.current < health.max);
            if (needs_work || damaged) && best.is_none_or(|(closest, _)| distance < closest) {
                let task = if needs_work { BuildTask::Assist { target: other.id } } else { BuildTask::Repair { target: other.id } };
                best = Some((distance, task));
            }
        };
        let (x, y) = (here.x.to_bits(), here.y.to_bits());
        self.spatial_grid.for_each_candidate(Some(team), Layer::Structure, x, y, radius.to_bits(), &mut consider);
        self.spatial_grid.for_each_candidate(Some(team), Layer::Mobile, x, y, radius.to_bits(), &mut consider);
        best.map(|(_, task)| task)
    }
}
