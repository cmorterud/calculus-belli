//! Commands into orders: what each one a player gives does, and the orders a unit has waiting.

use super::*;

/// A spread attack gives each unit this many of the largest member's radii across its fan.
const SPREAD_SPACING_RADII: i32 = 4;

impl SimWorld {
    pub fn step_commands(&mut self, commands: &[SimCommand]) {
        for command in commands {
            // No order sends a unit off the map: a place past its edge is taken as the nearest
            // point on it. Units can still be out there, aircraft after a pass, and come back.
            // Nor does one that makes no sense do anything (`sensible`).
            if let Some(command) = self.sensible(command) {
                self.apply_command(&command);
            }
        }
        self.step_order_queues();
    }

    fn apply_command(&mut self, command: &SimCommand) {
        {
            match command {
                // A move whose formation faces the way the player dragged, and whose units turn
                // to face it once there. Only moves take a facing; anything else is given as is.
                SimCommand::Faced { facing, order } => {
                    let facing = facing.normalized();
                    let moves = matches!(**order, SimCommand::Move { .. } | SimCommand::AttackMove { .. } | SimCommand::QueueMove { .. } | SimCommand::FormationMove { .. });
                    self.order_facing = (moves && facing != Vec2Fp::ZERO).then_some(facing);
                    self.apply_command(order);
                    self.order_facing = None;
                    self.order_grid = None;
                }
                SimCommand::Move { units, goal } => {
                    self.clear_unit_plans(units);
                    self.assign_route(units, OrderKind::Move, *goal, None);
                }
                SimCommand::AttackMove { units, goal } => {
                    self.clear_unit_plans(units);
                    self.assign_route(units, OrderKind::AttackMove, *goal, None);
                }
                SimCommand::Follow { units, target } => {
                    if let Some(position) = self.unit_position(*target) {
                        let followers: Vec<SimId> = units.iter().copied().filter(|id| id != target).collect();
                        self.clear_unit_plans(&followers);
                        self.assign_route(&followers, OrderKind::Move, position.xy(), Some(*target));
                    }
                }
                SimCommand::Stop { units } => {
                    self.clear_unit_plans(units);
                    for &id in units {
                        self.set_order(id, Order::IDLE);
                    }
                }
                SimCommand::Attack { units, target } => self.command_attack(units, *target),
                SimCommand::SpreadAttack { units, goal, queued } => self.command_spread_attack(units, *goal, *queued),
                SimCommand::AttackGround { units, point } => self.command_attack_ground(units, *point),
                SimCommand::Discharge { unit, target } => self.command_discharge(*unit, *target),
                SimCommand::QueueMove { units, goal, attack } => self.queue_move(units, *goal, *attack, false),
                SimCommand::QueueAttack { units, target } => self.queue_attack(units, *target),
                SimCommand::FormationMove { units, goal, attack, queued: true } => self.queue_move(units, *goal, *attack, true),
                SimCommand::FormationMove { units, goal, attack, queued: false } => {
                    self.clear_unit_plans(units);
                    let kind = if *attack { OrderKind::AttackMove } else { OrderKind::Move };
                    for (id, order) in self.plan_orders(units, kind, *goal, None, false, true) {
                        self.set_order(id, order);
                    }
                }
                SimCommand::MoveOrder { units, task, goal } => self.move_order(units, *task, *goal),
                SimCommand::Enhance { units, enhancement } => {
                    for &id in units {
                        self.start_enhancement(id, *enhancement);
                    }
                }
                SimCommand::Teleport { units, point } => self.command_teleport(units, *point),
                SimCommand::SelfDestruct { units } => self.command_self_destruct(units),
                SimCommand::Refit { units, staging } => self.command_refit(units, *staging),
                SimCommand::Dock { units, staging, queued } => self.command_dock(units, *staging, *queued),
                SimCommand::Load { units, transport } => self.command_load(units, *transport, true),
                SimCommand::Unload { transports, point } => self.command_unload(transports, *point),
                other => self.apply_production_command(other),
            }
        }
    }

    /// The command as it can be carried out: with every place it names moved onto the map, and each
    /// unit in it once. None if it names a type of unit, an enhancement or a cell there is none
    /// of, or queues a task no player can give. Online, a command is whatever another machine
    /// sent, and before this one naming a unit type past the end of the list stopped the match for
    /// every player in it.
    fn sensible(&self, command: &SimCommand) -> Option<SimCommand> {
        let on = |point: &Vec2Fp| self.terrain.onto_map(*point);
        let cells = self.terrain.cells_per_side() as u32;
        let made = |blueprint: &super::super::blueprints::BlueprintId| self.blueprints.contains(*blueprint).then_some(());
        let on_a_cell = |x: &u32, y: &u32| (*x < cells && *y < cells).then_some(());
        let mut command = command.clone();
        if let Some(units) = command.units_mut() {
            let mut seen = BTreeSet::new();
            units.retain(|&id| seen.insert(id));
        }
        match &mut command {
            SimCommand::Move { goal, .. }
            | SimCommand::AttackMove { goal, .. }
            | SimCommand::QueueMove { goal, .. }
            | SimCommand::FormationMove { goal, .. }
            | SimCommand::SpreadAttack { goal, .. }
            | SimCommand::MoveOrder { goal, .. } => *goal = on(goal),
            SimCommand::AttackGround { point, .. } | SimCommand::Unload { point, .. } | SimCommand::Teleport { point, .. } | SimCommand::SetRally { point, .. } | SimCommand::MoveRally { point, .. } => *point = on(point),
            SimCommand::AddRally { stop, .. } => stop.point = on(&stop.point),
            SimCommand::Patrol { points, .. } => points.iter_mut().for_each(|point| *point = on(point)),
            SimCommand::Faced { order, .. } => **order = self.sensible(order)?,
            SimCommand::Build { blueprint, cell_x, cell_y, .. } => {
                made(blueprint)?;
                on_a_cell(cell_x, cell_y)?;
            }
            SimCommand::MoveBuild { cell_x, cell_y, .. } => on_a_cell(cell_x, cell_y)?,
            SimCommand::QueueUnit { blueprint, .. } | SimCommand::RemoveQueued { blueprint, .. } | SimCommand::RemoveQueuedBefore { blueprint, .. } => made(blueprint)?,
            SimCommand::Enhance { enhancement, .. } => (usize::from(enhancement.0) < self.blueprints.enhancements().count()).then_some(())?,
            // Builds and walks have orders of their own, which look at what the builder can build,
            // and make the route.
            SimCommand::QueueTask { task, .. } => match task {
                BuildTask::Build { .. } | BuildTask::Walk { .. } => return None,
                BuildTask::Finish { job, .. } => *job = super::super::components::FinishJob::Unseen,
                BuildTask::Assist { .. } | BuildTask::Reclaim { .. } | BuildTask::Repair { .. } | BuildTask::Capture { .. } => {}
            },
            _ => {}
        }
        Some(command)
    }

    /// A spread attack (`SimCommand::SpreadAttack`): each lane of `plan_spread` attack-moves to
    /// the point it swings out to, on a route of its own, with aircraft each making for their
    /// own point in the lane, and then the whole group attack-moves over the goal, aircraft
    /// each over their own point of the front. Both legs are attack-moves, so every weapon
    /// fires at whatever comes in reach all the way.
    fn command_spread_attack(&mut self, units: &[SimId], goal: Vec2Fp, queued: bool) {
        let mut seen = BTreeSet::new();
        let mut members = Vec::with_capacity(units.len());
        let mut largest_radius = 0;
        let mut fliers = BTreeSet::new();
        for &id in units {
            let Some((_, entity)) = self.find_unit(id) else { continue };
            let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
            if stats.is_structure || !seen.insert(id) {
                continue;
            }
            if stats.move_class == MoveClass::Air {
                fliers.insert(id);
            }
            largest_radius = largest_radius.max(stats.radius.to_bits());
            let here = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
            let start = if queued { self.planned_end(entity, here) } else { here };
            drop(stats);
            members.push((id, start));
        }
        if members.is_empty() {
            return;
        }
        let spread = super::super::formation::plan_spread(&members, goal, Fp::from_bits(largest_radius.saturating_mul(SPREAD_SPACING_RADII)), fliers.len() == members.len());
        let ids: Vec<SimId> = members.iter().map(|&(id, _)| id).collect();
        if !queued {
            self.clear_unit_plans(&ids);
        }
        for (lane, point) in &spread.lanes {
            let lane_ids: Vec<SimId> = lane.iter().map(|&index| ids[index]).collect();
            let mut orders = self.plan_orders(&lane_ids, OrderKind::AttackMove, *point, None, queued, false);
            for (id, order) in &mut orders {
                if fliers.contains(id) {
                    let index = lane[lane_ids.iter().position(|other| other == id).expect("planned for the lane")];
                    order.slot = Some(spread.approach[index]);
                }
            }
            for (id, order) in orders {
                if queued {
                    self.enqueue_order(id, order);
                } else {
                    self.set_order(id, order);
                }
            }
        }
        for (id, mut order) in self.plan_orders(&ids, OrderKind::AttackMove, goal, None, true, false) {
            if fliers.contains(&id) {
                order.slot = Some(spread.strike[ids.iter().position(|other| *other == id).expect("planned for the group")]);
            }
            self.enqueue_order(id, order);
        }
    }

    fn queue_move(&mut self, units: &[SimId], goal: Vec2Fp, attack: bool, formation: bool) {
        let mobile: Vec<SimId> = units
            .iter()
            .copied()
            .filter(|id| self.find_unit(*id).is_some_and(|(_, entity)| !self.ecs.get::<&UnitStats>(entity).expect("units have stats").is_structure))
            .collect();
        let kind = if attack { OrderKind::AttackMove } else { OrderKind::Move };
        for (id, order) in self.plan_orders(&mobile, kind, goal, None, true, formation) {
            self.enqueue_order(id, order);
        }
    }

    /// An attack on one enemy, after what the units are already doing. Its route follows the
    /// target from now on, so that the attack goes wherever the target has got to by its turn.
    fn queue_attack(&mut self, units: &[SimId], target: SimId) {
        let Some(position) = self.unit_position(target) else {
            return;
        };
        let armed = self.armed_against(units, target);
        for (id, order) in self.plan_orders(&armed, OrderKind::Attack, position.xy(), Some(target), true, false) {
            self.enqueue_order(id, order);
        }
    }

    /// Puts an order at the end of a unit's queue: a builder's tasks, or the order queue.
    pub(in crate::sim) fn enqueue_order(&mut self, id: SimId, order: Order) {
        let (_, entity) = self.find_unit(id).expect("orders are planned for live units");
        self.end_patrol(id, entity);
        if self.ecs.get::<&Builder>(entity).is_ok() {
            self.adopt_current_order(id);
            self.ecs.get::<&mut Builder>(entity).expect("just checked").tasks.push(BuildTask::Walk { order, started: false });
        } else if self.ecs.get::<&OrderQueue>(entity).is_ok() {
            self.ecs.get::<&mut OrderQueue>(entity).expect("just checked").0.push(order);
        } else {
            self.ecs.insert_one(entity, OrderQueue(vec![order])).expect("unit is live");
            let at = self.order_queues.partition_point(|queue| queue.0 < id);
            self.order_queues.insert(at, (id, entity));
        }
    }

    /// Starts an order that was waiting its turn. A queued attack fires only at its target,
    /// as one given straight away does; if the target is gone, its route is handed back and
    /// nothing starts. Returns whether the order started.
    pub(in crate::sim) fn start_queued_order(&mut self, id: SimId, order: Order) -> bool {
        if order.kind == OrderKind::Refit {
            return self.start_queued_refit(id, order);
        }
        if order.kind == OrderKind::Attack {
            let Some(target) = self.flow_field.follow_target(order.route) else {
                self.flow_field.release(order.route);
                return false;
            };
            // One captured since by its own side is no enemy any more, and is left alone.
            if self.on_one_team(id, target) {
                self.flow_field.release(order.route);
                return false;
            }
            if let Some(mut combat) = self.find_unit(id).and_then(|(_, entity)| self.ecs.get::<&mut Combat>(entity).ok()) {
                (combat.forced_target, combat.chasing) = (Some(target), false);
            }
        }
        self.set_order(id, order);
        true
    }

    /// Whether two units are on the same team.
    pub(super) fn on_one_team(&self, a: SimId, b: SimId) -> bool {
        let team = |id: SimId| self.find_unit(id).and_then(|(_, entity)| self.ecs.get::<&UnitStats>(entity).ok().map(|stats| stats.team));
        team(a).is_some() && team(a) == team(b)
    }

    fn move_order(&mut self, units: &[SimId], task: BuildTask, goal: Vec2Fp) {
        let BuildTask::Walk { order: old, .. } = task else {
            return;
        };
        // Attacks and follow orders have targets of their own to go to.
        if !matches!(old.kind, OrderKind::Move | OrderKind::AttackMove) || self.flow_field.is_following(old.route) {
            return;
        }
        let holders: Vec<SimId> = units.iter().copied().filter(|id| self.holds_route(*id, old.route)).collect();
        // A formation move stays one.
        let formation = self.formations.contains_key(&old.route);
        for (id, new) in self.plan_orders(&holders, old.kind, goal, None, false, formation) {
            let (_, entity) = self.find_unit(id).expect("just checked");
            let mut waiting = false;
            let mut in_tasks = false;
            if let Ok(mut builder) = self.ecs.get::<&mut Builder>(entity) {
                let at = builder.tasks.iter().position(|task| matches!(task, BuildTask::Walk { order, .. } if order.route == old.route));
                if let Some(at) = at {
                    let started = matches!(builder.tasks[at], BuildTask::Walk { started: true, .. });
                    builder.tasks[at] = BuildTask::Walk { order: new, started };
                    in_tasks = true;
                    waiting = !started;
                }
            }
            if !in_tasks {
                if let Ok(mut queue) = self.ecs.get::<&mut OrderQueue>(entity) {
                    if let Some(at) = queue.0.iter().position(|order| order.route == old.route) {
                        queue.0[at] = new;
                        waiting = true;
                    }
                }
            }
            if waiting {
                // Its order has not started, so only the reference it held needs handing back.
                self.flow_field.release(old.route);
            } else {
                self.set_order(id, new);
            }
        }
    }

    /// Starts the next queued order for units that have finished the last one.
    fn step_order_queues(&mut self) {
        let mut index = 0;
        while index < self.order_queues.len() {
            let (id, entity) = self.order_queues[index];
            // An aircraft gone to refuel goes on once it is done.
            let refitting = self.ecs.get::<&Flight>(entity).is_ok_and(|flight| flight.refit.is_some());
            if self.ecs.get::<&Order>(entity).expect("units have orders").kind == OrderKind::Idle && !refitting {
                let mut queue = self.ecs.get::<&mut OrderQueue>(entity).expect("queue list only holds queues");
                let next = queue.0.remove(0);
                let finished = queue.0.is_empty();
                drop(queue);
                let started = self.start_queued_order(id, next);
                if finished {
                    self.ecs.remove_one::<OrderQueue>(entity).expect("just checked");
                    self.order_queues.remove(index);
                    continue;
                }
                if !started {
                    // An attack on something already gone: straight on to the next order.
                    continue;
                }
            }
            index += 1;
        }
    }

    pub(in crate::sim) fn end_patrol(&mut self, id: SimId, entity: hecs::Entity) {
        if self.ecs.remove_one::<Patrol>(entity).is_ok() {
            self.patrols.retain(|patrol| patrol.0 != id);
        }
    }

    /// Hands back the routes held by orders that never started.
    pub(super) fn release_waiting_orders(&mut self, id: SimId, entity: hecs::Entity) {
        if let Ok(builder) = self.ecs.get::<&Builder>(entity) {
            for task in &builder.tasks {
                if let BuildTask::Walk { order, started: false } = task {
                    self.flow_field.release(order.route);
                }
            }
        }
        if let Ok(queue) = self.ecs.remove_one::<OrderQueue>(entity) {
            for order in &queue.0 {
                self.flow_field.release(order.route);
            }
            self.order_queues.retain(|queue| queue.0 != id);
        }
    }

    /// Where a unit will be once it has done everything it has been told to, so that the
    /// next group order can line up from there.
    pub(in crate::sim) fn planned_end(&self, entity: hecs::Entity, here: Vec2Fp) -> Vec2Fp {
        let order_end = |order: &Order| order.slot.or_else(|| self.flow_field.goal(order.route));
        if let Ok(builder) = self.ecs.get::<&Builder>(entity) {
            match builder.tasks.last() {
                Some(BuildTask::Walk { order, .. }) => return order_end(order).unwrap_or(here),
                Some(BuildTask::Build { blueprint, cell_x, cell_y, .. }) => {
                    let unit = self.blueprints.get(*blueprint);
                    return super::super::production::cell_center(*cell_x, *cell_y, u32::from(unit.footprint));
                }
                Some(_) => return here,
                None => {}
            }
        }
        if let Some(order) = self.ecs.get::<&OrderQueue>(entity).ok().and_then(|queue| queue.0.last().copied()) {
            return order_end(&order).unwrap_or(here);
        }
        let order = *self.ecs.get::<&Order>(entity).expect("units have orders");
        if order.kind == OrderKind::Idle { here } else { order_end(&order).unwrap_or(here) }
    }

    /// Forgets a unit's patrol, build tasks, and forced target. A new order replaces them.
    pub(in crate::sim) fn clear_unit_plans(&mut self, units: &[SimId]) {
        for &id in units {
            let Some((_, entity)) = self.find_unit(id) else {
                continue;
            };
            if let Ok(mut combat) = self.ecs.get::<&mut Combat>(entity) {
                combat.forced_target = None;
                combat.ground_target = None;
                combat.chasing = false;
                combat.line_blocked = false;
                combat.closing = None;
                // An aircraft's old fire-control target must not survive a replacement order.
                if self.ecs.get::<&Flight>(entity).is_ok() {
                    combat.target = None;
                }
            }
            if let Ok(mut factory) = self.ecs.get::<&mut super::super::components::Factory>(entity) {
                factory.assisting = None;
            }
            let _ = self.ecs.remove_one::<DischargeOrder>(entity);
            // And an aircraft's trip to refuel.
            if let Ok(mut flight) = self.ecs.get::<&mut Flight>(entity) {
                flight.set_refit(None);
            }
            // A new order cancels a commander's upgrade, enhancement, or teleport, and what was
            // spent on it is lost.
            if self.ecs.remove_one::<Upgrading>(entity).is_ok() {
                self.upgrading.retain(|unit| unit.0 != id);
            }
            self.cancel_enhancement(id, entity);
            // And boarding a transport, or setting its load down: told to stop, or to go
            // elsewhere, beside its transport, a tank got in all the same.
            if self.ecs.remove_one::<super::super::components::Boarding>(entity).is_ok() {
                self.boarding.retain(|unit| unit.0 != id);
            }
            if let Ok(mut transport) = self.ecs.get::<&mut Transport>(entity) {
                transport.unload = None;
                transport.gathering = false;
            }
            self.release_waiting_orders(id, entity);
            if let Ok(mut builder) = self.ecs.get::<&mut Builder>(entity) {
                builder.tasks.clear();
                builder.cut_off.clear();
            }
            self.end_patrol(id, entity);
        }
    }

    fn command_discharge(&mut self, unit: SimId, target: SimId) {
        let Some((_, entity)) = self.find_unit(unit) else {
            return;
        };
        let Some((_, target_entity)) = self.find_unit(target) else {
            return;
        };
        let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;
        let is_enemy = self.ecs.get::<&UnitStats>(target_entity).is_ok_and(|stats| stats.team != team);
        if self.ecs.get::<&DischargeWeapon>(entity).is_err() || !is_enemy {
            return;
        }
        self.clear_unit_plans(&[unit]);
        self.ecs.insert_one(entity, DischargeOrder { target }).expect("unit is live");
        let position = self.unit_position(target).expect("just found").xy();
        self.assign_route(&[unit], OrderKind::Move, position, Some(target));
    }

    /// Those of `units` with a weapon that can hit `target`: anti-air for an aircraft, a
    /// torpedo for a submarine, and for anything else, a ground weapon, or a torpedo for what is on
    /// the water: a ship, or a structure built there.
    fn armed_against(&self, units: &[SimId], target: SimId) -> Vec<SimId> {
        let (target_flies, target_dives, target_sails, target_is_submarine) = self.find_unit(target).map_or((false, false, false, false), |(_, entity)| {
            let flies = self.ecs.get::<&Flight>(entity).is_ok_and(|flight| flight.airborne());
            let class = self.ecs.get::<&UnitStats>(entity).map_or(MoveClass::Land, |stats| stats.move_class);
            let up = self.surfaced.binary_search(&target).is_ok();
            let built_on_water = self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.is_structure) && self.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| self.blueprints.get(unit.0).on_water);
            (flies, class == MoveClass::Submarine && !up, class == MoveClass::Naval || built_on_water || (class == MoveClass::Submarine && up), class == MoveClass::Submarine)
        });
        units
            .iter()
            .copied()
            .filter(|id| *id != target)
            .filter(|id| {
                self.find_unit(*id).is_some_and(|(_, entity)| {
                    let anti_air = self.ecs.get::<&AntiAir>(entity).ok().map(|anti_air| *anti_air);
                    let hunter = self.ecs.get::<&super::super::components::Torpedo>(entity).ok().map(|torpedo| *torpedo);
                    let torpedo = hunter.is_some();
                    let submarines_only = hunter.is_some_and(|torpedo| torpedo.submarines_only);
                    let reaches = |air: bool, ground: bool, torpedo: bool, submarines_only: bool| {
                        if submarines_only {
                            target_is_submarine
                        } else if target_dives {
                            torpedo
                        } else if target_flies {
                            air
                        } else {
                            ground || (torpedo && target_sails)
                        }
                    };
                    let main_can = reaches(anti_air.is_some() && !torpedo, anti_air.is_none_or(|anti_air| anti_air.also_ground) && !torpedo, torpedo, submarines_only);
                    // Or any of its extra weapons can.
                    let extra_can = self
                        .ecs
                        .get::<&super::super::components::ExtraWeapons>(entity)
                        .is_ok_and(|extras| extras.0.iter().any(|weapon| reaches(weapon.hits_air, weapon.hits_ground, weapon.torpedo, weapon.submarines_only)));
                    let can_hit = main_can || extra_can;
                    can_hit && self.ecs.get::<&Combat>(entity).is_ok_and(|combat| combat.range > Fp::ZERO)
                })
            })
            .collect()
    }

    fn command_attack(&mut self, units: &[SimId], target: SimId) {
        let Some(position) = self.unit_position(target) else {
            // A structure the team remembers, gone since without its knowing: its units fire at
            // where it was, and find nothing.
            let team = units.iter().find_map(|&id| self.find_unit(id).and_then(|(_, entity)| self.ecs.get::<&UnitStats>(entity).ok().map(|stats| stats.team)));
            let remembered = team.and_then(|team| {
                let known = &self.known_structures[team.index()];
                known.binary_search_by_key(&target, |record| record.id).ok().map(|index| known[index])
            });
            if let Some(record) = remembered {
                self.command_attack_ground(units, Vec2Fp::new(Fp::from_bits(record.x), Fp::from_bits(record.y)));
            }
            return;
        };
        let armed = self.armed_against(units, target);
        self.clear_unit_plans(&armed);
        self.assign_targeted_attack(&armed, target, position.xy(), false);
    }

    /// Fire control and the follow route must name the same enemy. An automatic
    /// pursuit may give up a lost target; an explicit attack keeps its target.
    pub(super) fn assign_targeted_attack(&mut self, armed: &[SimId], target: SimId, position: Vec2Fp, chasing: bool) {
        for &id in armed {
            let (_, entity) = self.find_unit(id).expect("attackers are live units");
            let mut combat = self.ecs.get::<&mut Combat>(entity).expect("attackers have weapons");
            (combat.forced_target, combat.chasing) = (Some(target), chasing);
        }
        self.assign_route(armed, OrderKind::Attack, position, Some(target));
    }

    /// Armed units fire at a spot until told otherwise, and those that can walk go into range.
    /// The spot can be anywhere on the map, even out of sight.
    fn command_attack_ground(&mut self, units: &[SimId], point: Vec2Fp) {
        if !self.terrain.in_bounds(point) {
            return;
        }
        let armed: Vec<SimId> = units
            .iter()
            .copied()
            .filter(|id| self.find_unit(*id).is_some_and(|(_, entity)| self.ecs.get::<&Combat>(entity).is_ok_and(|combat| combat.range > Fp::ZERO)))
            .collect();
        self.clear_unit_plans(&armed);
        let mut walkers = Vec::with_capacity(armed.len());
        for &id in &armed {
            let (_, entity) = self.find_unit(id).expect("just checked");
            let mut combat = self.ecs.get::<&mut Combat>(entity).expect("just checked");
            combat.ground_target = Some(point);
            combat.target = None;
            drop(combat);
            if self.ecs.get::<&UnitStats>(entity).expect("units have stats").is_structure {
                continue;
            }
            walkers.push(id);
        }
        self.assign_route(&walkers, OrderKind::Attack, point, None);
    }

    pub(in crate::sim) fn set_order(&mut self, id: SimId, order: Order) {
        if let Some((_, entity)) = self.find_unit(id) {
            let mut current = self.ecs.get::<&mut Order>(entity).expect("units have orders");
            if current.kind != OrderKind::Idle {
                self.flow_field.release(current.route);
            }
            *current = order;
            if let Ok(mut flight) = self.ecs.get::<&mut Flight>(entity) {
                if flight.move_landing.take().is_some() {
                    flight.spot = None;
                }
            }
        }
    }
}
