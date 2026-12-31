//! What the player's building commands do: sites, factory queues, upgrades, and the tasks a builder
//! keeps in line.

use super::*;

impl SimWorld {
    pub(in crate::sim) fn apply_production_command(&mut self, command: &SimCommand) {
        match command {
            SimCommand::Patrol { units, points, queued } => {
                if points.is_empty() {
                    return;
                }
                if !*queued {
                    self.clear_unit_plans(units);
                }
                for &id in units {
                    if self.find_unit(id).is_none() {
                        continue;
                    }
                    let (_, entity) = self.find_unit(id).expect("just checked");
                    // Queued onto a patrol, its points join the loop, as Shift-clicking more patrol
                    // points does: the first point, where the queue ends, is already on it.
                    if *queued {
                        if let Ok(mut patrol) = self.ecs.get::<&mut Patrol>(entity) {
                            patrol.points.extend(points.iter().skip(1).copied());
                            continue;
                        }
                    } else {
                        self.set_order(id, Order::IDLE);
                    }
                    self.ecs.insert_one(entity, Patrol { points: points.clone(), next: 0 }).expect("unit is live");
                    // Keep the list sorted, since it is usually a small, recent change.
                    let at = self.patrols.partition_point(|patrol| patrol.0 < id);
                    self.patrols.insert(at, (id, entity));
                }
            }
            SimCommand::Build { units, blueprint, cell_x, cell_y, queued } => {
                let builders = self.units_that_can_build(units, *blueprint);
                // A commander being fitted with an fabrication pack can already queue what the
                // suite unlocks. That waits behind the suite, so it is queued whatever the order
                // says, and never cancels the suite.
                let after_suite: Vec<SimId> = units
                    .iter()
                    .copied()
                    .filter(|id| {
                        self.find_unit(*id).is_some_and(|(_, entity)| {
                            let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;
                            self.ecs.get::<&Builder>(entity).is_ok() && self.can_build_after_suite(entity, *blueprint) && self.support_allowed(team, *blueprint)
                        })
                    })
                    .collect();
                self.push_task(&after_suite, BuildTask::Build { blueprint: *blueprint, cell_x: *cell_x, cell_y: *cell_y, site: None });
                if !*queued {
                    self.clear_unit_plans(&builders);
                    for &id in &builders {
                        self.set_order(id, Order::IDLE);
                    }
                }
                let task = BuildTask::Build { blueprint: *blueprint, cell_x: *cell_x, cell_y: *cell_y, site: None };
                if *queued {
                    for &id in &builders {
                        self.adopt_current_order(id);
                    }
                }
                self.push_task(&builders, task);
                // The other mobile builders in the selection, which cannot build it, drop what they
                // were doing and help the first that can: told to build something new, a selection
                // builds that, and nothing else goes on being built.
                if !*queued {
                    if let Some(&lead) = builders.first() {
                        let helpers: Vec<SimId> = units
                            .iter()
                            .copied()
                            .filter(|id| !builders.contains(id) && !after_suite.contains(id))
                            .filter(|id| {
                                self.find_unit(*id).is_some_and(|(_, entity)| {
                                    self.ecs.get::<&Builder>(entity).is_ok() && self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| !stats.is_structure)
                                })
                            })
                            .collect();
                        self.replace_tasks(&helpers, BuildTask::Assist { target: lead });
                    }
                }
            }
            SimCommand::MoveBuild { units, task, cell_x, cell_y } => {
                let BuildTask::Build { blueprint, .. } = *task else {
                    return;
                };
                for &id in units {
                    let Some((_, entity)) = self.find_unit(id) else {
                        continue;
                    };
                    let Ok(mut builder) = self.ecs.get::<&mut Builder>(entity) else {
                        continue;
                    };
                    // A site that has been started stays where it is.
                    let at = builder.tasks.iter().position(|other| other.is_same_order(task) && matches!(other, BuildTask::Build { site: None, .. }));
                    let Some(at) = at else {
                        continue;
                    };
                    builder.tasks[at] = BuildTask::Build { blueprint, cell_x: *cell_x, cell_y: *cell_y, site: None };
                    drop(builder);
                    // It may be walking to the old spot.
                    if at == 0 {
                        self.set_order(id, Order::IDLE);
                    }
                }
            }
            SimCommand::QueueTask { units, task } => {
                let builders: Vec<SimId> = units
                    .iter()
                    .copied()
                    .filter(|id| self.find_unit(*id).is_some_and(|(_, entity)| self.ecs.get::<&Builder>(entity).is_ok()))
                    .collect();
                for &id in &builders {
                    let (_, entity) = self.find_unit(id).expect("just checked");
                    self.end_patrol(id, entity);
                    self.adopt_current_order(id);
                }
                self.push_task(&builders, *task);
            }
            SimCommand::Assist { units, target } => {
                self.replace_tasks(units, BuildTask::Assist { target: *target });
                // Factories told to assist another factory take work from its queue.
                if self.factory_entity(*target).is_some() {
                    let team = self.find_unit(*target).and_then(|(_, entity)| self.ecs.get::<&UnitStats>(entity).ok().map(|stats| stats.team));
                    for &id in units.iter().filter(|&&id| id != *target) {
                        let Some(entity) = self.factory_entity(id) else { continue };
                        if self.ecs.get::<&UnitStats>(entity).ok().map(|stats| stats.team) == team {
                            self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories").assisting = Some(*target);
                        }
                    }
                }
            }
            SimCommand::Reclaim { units, target } => self.replace_tasks(units, BuildTask::Reclaim { target: *target }),
            SimCommand::Repair { units, target } => self.replace_tasks(units, BuildTask::Repair { target: *target }),
            SimCommand::Capture { units, target } => self.replace_tasks(units, BuildTask::Capture { target: *target }),
            SimCommand::Finish { units, target } => self.replace_tasks(units, BuildTask::Finish { target: *target, job: FinishJob::Unseen }),
            SimCommand::QueueUnit { factory, blueprint, count } => {
                let Some(entity) = self.factory_entity(*factory) else {
                    return;
                };
                let current = self.ecs.get::<&Blueprinted>(entity).expect("factories have blueprints").0;
                let unit = self.blueprints.get(current);
                let is_upgrade = unit.upgrades_to == Some(*blueprint);
                let mut factory = self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories");
                // Always added at the end, so it can only come out after the upgrade has finished.
                let after_upgrade = unit
                    .upgrades_to
                    .is_some_and(|upgrade| factory.queue.contains(&upgrade) && self.blueprints.get(upgrade).builds.contains(blueprint));
                // Only what its owner's faction fields (`factions` in data/units.toml).
                let fielded = self.blueprints.get(*blueprint).fielded_by(self.faction_of(self.owner_of(entity)));
                if fielded && (unit.builds.contains(blueprint) || is_upgrade || after_upgrade) {
                    if is_upgrade {
                        // A factory only upgrades once, however many times it is asked.
                        if !factory.queue.contains(blueprint) {
                            factory.queue.push(*blueprint);
                        }
                    } else {
                        factory.queue.extend(std::iter::repeat_n(*blueprint, (*count).min(100) as usize));
                    }
                }
            }
            SimCommand::ClearQueue { factory } => {
                if let Some(entity) = self.factory_entity(*factory) {
                    let mut factory = self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories");
                    factory.queue.clear();
                    factory.progress = Res::ZERO;
                    factory.assisting = None;
                }
            }
            SimCommand::SetPaused { units, paused } => {
                for &id in units {
                    let Some((_, entity)) = self.find_unit(id) else {
                        continue;
                    };
                    let has_upkeep = self.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| self.blueprints.get(unit.0).upkeep > Res::ZERO);
                    let pausable = self.ecs.get::<&Factory>(entity).is_ok() || self.ecs.get::<&MissileQueue>(entity).is_ok() || self.ecs.get::<&Construction>(entity).is_ok() || self.ecs.get::<&Shield>(entity).is_ok() || has_upkeep;
                    if !pausable {
                        continue;
                    }
                    if *paused {
                        self.ecs.insert_one(entity, Paused).expect("unit is live");
                    } else {
                        let _ = self.ecs.remove_one::<Paused>(entity);
                    }
                    // A paused extractor makes nothing.
                    self.economy_dirty = true;
                }
            }
            SimCommand::CancelTask { units, task } => {
                for &id in units {
                    let Some((_, entity)) = self.find_unit(id) else {
                        continue;
                    };
                    let Ok(mut builder) = self.ecs.get::<&mut Builder>(entity) else {
                        self.cancel_queued_walk(id, entity, task);
                        continue;
                    };
                    let Some(index) = builder.tasks.iter().position(|other| other.is_same_order(task)) else {
                        continue;
                    };
                    let removed = builder.tasks.remove(index);
                    drop(builder);
                    if let BuildTask::Walk { order, started: false } = removed {
                        self.flow_field.release(order.route);
                    }
                    // It may be walking to that order. The next tick starts it on whatever is left.
                    if index == 0 {
                        self.set_order(id, Order::IDLE);
                    }
                }
            }
            SimCommand::RemoveQueued { factory, blueprint } => {
                self.remove_queued(*factory, *blueprint, 0);
            }
            SimCommand::RemoveQueuedBefore { factory, blueprint, later, count } => {
                for _ in 0..*count {
                    if !self.remove_queued(*factory, *blueprint, *later) {
                        break;
                    }
                }
            }
            SimCommand::SetCloak { units, on } => {
                for &id in units {
                    let Some((_, entity)) = self.find_unit(id) else {
                        continue;
                    };
                    // Only one with a cloak: a radar told to cloak did, and paid nothing for it.
                    if self.cloak_upkeep(entity).is_none() {
                        continue;
                    }
                    if let Ok(mut intel) = self.ecs.get::<&mut Intel>(entity) {
                        intel.cloak_on = *on;
                        intel.cloaked &= *on;
                    }
                }
            }
            SimCommand::SetSurfaced { units, surfaced } => {
                for &id in units {
                    let is_sub = self.find_unit(id).is_some_and(|(_, entity)| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.move_class == super::super::components::MoveClass::Submarine));
                    if !is_sub {
                        continue;
                    }
                    match (self.surfaced.binary_search(&id), *surfaced) {
                        (Err(at), true) => self.surfaced.insert(at, id),
                        (Ok(at), false) => {
                            self.surfaced.remove(at);
                        }
                        _ => {}
                    }
                    // Up onto the water, or back down below it, at once, as movement would put it.
                    let (_, entity) = self.find_unit(id).expect("just checked");
                    let radius = self.ecs.get::<&UnitStats>(entity).expect("units have stats").radius;
                    let water = self.terrain.water_level();
                    let height = if *surfaced { water + radius } else { water - super::super::world::dived_depth(radius) };
                    self.ecs.get::<&mut super::super::components::Position>(entity).expect("units have positions").0.z = height;
                }
            }
            SimCommand::Upgrade { units } => {
                for &id in units {
                    self.start_upgrade(id);
                }
            }
            SimCommand::CancelUpgrade { units } => {
                for &id in units {
                    let Some((_, entity)) = self.find_unit(id) else {
                        continue;
                    };
                    let structure = self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.is_structure);
                    if structure && self.ecs.remove_one::<Upgrading>(entity).is_ok() {
                        self.upgrading.retain(|unit| unit.0 != id);
                    }
                }
            }
            SimCommand::SetRepeat { factory, repeat } => {
                if let Some(entity) = self.factory_entity(*factory) {
                    self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories").repeat = *repeat;
                }
            }
            SimCommand::BuildMissiles { silos, count } => {
                for &id in silos {
                    if let Some(mut queue) = self.silo_entity(id).and_then(|entity| self.ecs.get::<&mut MissileQueue>(entity).ok()) {
                        queue.ordered = queue.ordered.saturating_add((*count).min(100)).min(100);
                    }
                }
            }
            SimCommand::RemoveMissiles { silos, count } => {
                for &id in silos {
                    if let Some(mut queue) = self.silo_entity(id).and_then(|entity| self.ecs.get::<&mut MissileQueue>(entity).ok()) {
                        queue.ordered = queue.ordered.saturating_sub(*count);
                        // With nothing left to build, the one under way is given up.
                        if !queue.wants() {
                            queue.progress = Res::ZERO;
                        }
                    }
                }
            }
            SimCommand::SetMissileRepeat { silos, repeat } => {
                for &id in silos {
                    if let Some(mut queue) = self.silo_entity(id).and_then(|entity| self.ecs.get::<&mut MissileQueue>(entity).ok()) {
                        queue.repeat = *repeat;
                        if !queue.wants() {
                            queue.progress = Res::ZERO;
                        }
                    }
                }
            }
            SimCommand::SetRally { factory, point } => {
                if let Some(entity) = self.factory_entity(*factory) {
                    let mut factory = self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories");
                    factory.rally = Some(*point);
                    factory.rally_route.clear();
                    factory.ferry = None;
                }
            }
            SimCommand::AddRally { factory, stop, queued } => {
                if let Some(entity) = self.factory_entity(*factory) {
                    let mut factory = self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories");
                    if *queued {
                        factory.add_rally_stop(*stop);
                    } else {
                        factory.set_rally_stops(vec![*stop]);
                        factory.ferry = None;
                    }
                }
            }
            SimCommand::MoveRally { factory, index, point } => {
                if let Some(entity) = self.factory_entity(*factory) {
                    let mut factory = self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories");
                    let mut stops = factory.rally_stops();
                    if let Some(stop) = stops.get_mut(*index as usize) {
                        stop.point = *point;
                        factory.set_rally_stops(stops);
                    }
                }
            }
            SimCommand::SetFerry { factory, transport } => {
                let team = |world: &Self, id: SimId| world.find_unit(id).and_then(|(_, entity)| world.ecs.get::<&UnitStats>(entity).ok().map(|stats| stats.team));
                let carries = self.transports.binary_search_by_key(transport, |unit| unit.0).is_ok();
                let same_side = team(self, *factory).is_some() && team(self, *factory) == team(self, *transport);
                if let (Some(entity), true) = (self.factory_entity(*factory), carries && same_side) {
                    self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories").ferry = Some(*transport);
                }
            }
            SimCommand::Move { .. }
            | SimCommand::Enhance { .. }
            | SimCommand::SendResources { .. }
            | SimCommand::GiveUnits { .. }
            | SimCommand::Teleport { .. }
            | SimCommand::SelfDestruct { .. }
            | SimCommand::Refit { .. }
            | SimCommand::Dock { .. }
            | SimCommand::Load { .. }
            | SimCommand::Unload { .. }
            | SimCommand::AttackMove { .. }
            | SimCommand::QueueMove { .. }
            | SimCommand::QueueAttack { .. }
            | SimCommand::FormationMove { .. }
            | SimCommand::Faced { .. }
            | SimCommand::SpreadAttack { .. }
            | SimCommand::AttackGround { .. }
            | SimCommand::Discharge { .. }
            | SimCommand::MoveOrder { .. }
            | SimCommand::Follow { .. }
            | SimCommand::Stop { .. }
            | SimCommand::Attack { .. } => {}
        }
    }

    /// Keeps a builder's current walk as the first thing in its queue, so that what is queued
    /// next waits for it, even if the next job happens to be within reach already.
    /// Starts a unit upgrading to what its blueprint upgrades to, if it can and is not already.
    fn start_upgrade(&mut self, id: SimId) {
        let Some((_, entity)) = self.find_unit(id) else {
            return;
        };
        let Ok(current) = self.ecs.get::<&Blueprinted>(entity).map(|unit| unit.0) else {
            return;
        };
        let Some(into) = self.blueprints.get(current).upgrades_to else {
            return;
        };
        if self.ecs.get::<&Factory>(entity).is_ok() {
            self.apply_production_command(&SimCommand::QueueUnit { factory: id, blueprint: into, count: 1 });
            return;
        }
        if self.ecs.get::<&Construction>(entity).is_ok() || self.ecs.get::<&Upgrading>(entity).is_ok() {
            return;
        }
        // A commander drops what it was doing, and stands still.
        if self.ecs.get::<&Builder>(entity).is_ok() {
            self.clear_unit_plans(&[id]);
            self.set_order(id, Order::IDLE);
        }
        self.ecs.insert_one(entity, Upgrading { into, progress: Res::ZERO }).expect("unit is live");
        let at = self.upgrading.partition_point(|unit| unit.0 < id);
        self.upgrading.insert(at, (id, entity));
    }

    pub(in crate::sim) fn adopt_current_order(&mut self, id: SimId) {
        let Some((_, entity)) = self.find_unit(id) else {
            return;
        };
        let order = *self.ecs.get::<&Order>(entity).expect("units have orders");
        if let Ok(mut builder) = self.ecs.get::<&mut Builder>(entity) {
            if builder.tasks.is_empty() && matches!(order.kind, OrderKind::Move | OrderKind::AttackMove) {
                builder.tasks.push(BuildTask::Walk { order, started: true });
            }
        }
    }

    /// Removes a walk from a unit that is not a builder, whether waiting or under way.
    fn cancel_queued_walk(&mut self, id: SimId, entity: hecs::Entity, task: &BuildTask) {
        let BuildTask::Walk { order: cancelled, .. } = task else {
            return;
        };
        let removed = self.ecs.get::<&mut OrderQueue>(entity).ok().and_then(|mut queue| {
            let index = queue.0.iter().position(|order| order.route == cancelled.route)?;
            queue.0.remove(index);
            Some(queue.0.is_empty())
        });
        if let Some(empty) = removed {
            self.flow_field.release(cancelled.route);
            if empty {
                self.ecs.remove_one::<OrderQueue>(entity).expect("just checked");
                self.order_queues.retain(|queue| queue.0 != id);
            }
            return;
        }
        let current = *self.ecs.get::<&Order>(entity).expect("units have orders");
        if current.kind != OrderKind::Idle && current.route == cancelled.route {
            self.set_order(id, Order::IDLE);
        }
    }

    fn silo_entity(&self, id: SimId) -> Option<hecs::Entity> {
        self.silos.binary_search_by_key(&id, |silo| silo.0).ok().map(|index| self.silos[index].1)
    }

    pub(super) fn factory_entity(&self, id: SimId) -> Option<hecs::Entity> {
        self.factories.binary_search_by_key(&id, |factory| factory.0).ok().map(|index| self.factories[index].1)
    }

    /// The highest tier of finished headquarters of a kind the team has, and at least 1, since
    /// any factory builds T1.
    pub fn headquarters_tier(&self, team: Team, kind: super::super::blueprints::FactoryKind) -> u8 {
        self.factories
            .iter()
            .filter(|&&(_, entity)| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == team) && self.ecs.get::<&Construction>(entity).is_err())
            .filter_map(|&(_, entity)| {
                let unit = self.blueprints.get(self.ecs.get::<&Blueprinted>(entity).ok()?.0);
                (unit.is_headquarters() && unit.factory_kind == Some(kind)).then_some(unit.tier)
            })
            .max()
            .unwrap_or(1)
    }

    /// Whether the team may have this: anything but a support factory, which needs a
    /// headquarters of its kind of at least its tier.
    pub fn support_allowed(&self, team: Team, blueprint: BlueprintId) -> bool {
        let unit = self.blueprints.get(blueprint);
        match (unit.support, unit.factory_kind) {
            (true, Some(kind)) => self.headquarters_tier(team, kind) >= unit.tier,
            _ => true,
        }
    }

    /// Whether a factory may work on an item now. A support factory builds nothing above its
    /// headquarters' tier, and upgrades only to a tier its headquarters has reached.
    pub(super) fn factory_may_build(&self, entity: hecs::Entity, item: BlueprintId) -> bool {
        let Ok(blueprint) = self.ecs.get::<&Blueprinted>(entity).map(|unit| unit.0) else {
            return false;
        };
        // Nothing its owner's faction does without, as for a factory helping an ally's.
        if !self.blueprints.get(item).fielded_by(self.faction_of(self.owner_of(entity))) {
            return false;
        }
        let unit = self.blueprints.get(blueprint);
        let (true, Some(kind)) = (unit.support, unit.factory_kind) else {
            return true;
        };
        let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;
        self.blueprints.get(item).tier <= self.headquarters_tier(team, kind)
    }

    fn units_that_can_build(&self, units: &[SimId], blueprint: BlueprintId) -> Vec<SimId> {
        units
            .iter()
            .copied()
            .filter(|id| {
                self.find_unit(*id).is_some_and(|(_, entity)| {
                    let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;
                    self.ecs.get::<&Builder>(entity).is_ok() && self.can_build(entity, blueprint) && self.support_allowed(team, blueprint)
                })
            })
            .collect()
    }

    fn push_task(&mut self, units: &[SimId], task: BuildTask) {
        for &id in units {
            if let Some((_, entity)) = self.find_unit(id) {
                if let Ok(mut builder) = self.ecs.get::<&mut Builder>(entity) {
                    builder.tasks.push(task);
                }
            }
        }
    }

    fn replace_tasks(&mut self, units: &[SimId], task: BuildTask) {
        let builders: Vec<SimId> = units
            .iter()
            .copied()
            .filter(|id| self.find_unit(*id).is_some_and(|(_, entity)| self.ecs.get::<&Builder>(entity).is_ok()))
            .collect();
        self.clear_unit_plans(&builders);
        for &id in &builders {
            self.set_order(id, Order::IDLE);
        }
        self.push_task(&builders, task);
    }

    /// Takes one of an item off a factory's queue: the last, but for the `later` after it. Whether
    /// there was one.
    fn remove_queued(&mut self, factory: SimId, blueprint: BlueprintId, later: u32) -> bool {
        let Some(entity) = self.factory_entity(factory) else {
            return false;
        };
        let mut factory = self.ecs.get::<&mut Factory>(entity).expect("factory list only holds factories");
        let Some(index) = factory.queue.iter().enumerate().rev().filter(|(_, item)| **item == blueprint).nth(later as usize).map(|(index, _)| index) else {
            return false;
        };
        factory.queue.remove(index);
        if index == 0 {
            factory.progress = Res::ZERO;
        }
        // Without its upgrade, a factory cannot build what was waiting for it.
        if self.blueprints.get(blueprint).is_factory_upgrade() {
            let current = self.ecs.get::<&Blueprinted>(entity).expect("factories have blueprints").0;
            let builds = &self.blueprints.get(current).builds;
            factory.queue.retain(|item| builds.contains(item));
        }
        true
    }
}
