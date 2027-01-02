//! What the interface is told of a team's economy and plans: queues, orders, rates, spending, and
//! who is idle.

use super::*;

impl SimWorld {
    /// The pending orders of one team's units. A plan never reveals what the team cannot
    /// see: a step at a hidden position, such as a fogged attack target, is left out.
    pub(in crate::sim) fn plans_for(&self, team: Team) -> Vec<UnitPlanView> {
        let mut plans = Vec::new();
        for &(id, entity) in &self.units {
            let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
            if stats.team != team || stats.is_structure {
                continue;
            }
            let mut steps = Vec::new();
            if let Ok(builder) = self.ecs.get::<&Builder>(entity) {
                for task in &builder.tasks {
                    if let Some(step) = self.task_step(task) {
                        steps.push(step);
                    }
                }
            }
            let order = *self.ecs.get::<&Order>(entity).expect("units have orders");
            // A builder's route only leads to its first task, which is already listed.
            if steps.is_empty() && order.kind != OrderKind::Idle {
                steps.extend(self.order_step(&order));
            }
            // An aircraft on its way to refuel, or on the pad, or waiting for one.
            if let Some(staging) = self.ecs.get::<&Flight>(entity).ok().and_then(|flight| flight.refit) {
                if let Some(at) = self.unit_position(staging) {
                    steps.push(self.plan_step(PlanStepKind::Support, at.xy(), 0));
                }
            }
            if let Ok(queue) = self.ecs.get::<&OrderQueue>(entity) {
                steps.extend(queue.0.iter().filter_map(|order| self.order_step(order)));
            }
            if let Ok(patrol) = self.ecs.get::<&Patrol>(entity) {
                let count = patrol.points.len() as u32;
                for offset in 0..count {
                    let point = patrol.points[((patrol.next + offset) % count) as usize];
                    steps.push(self.plan_step(PlanStepKind::Patrol, point, 0));
                }
            }
            steps.retain(|step| {
                !self.config.fog_of_war || step.kind != PlanStepKind::Attack || self.visibility.is_visible(team, step.x, step.y)
            });
            if !steps.is_empty() {
                plans.push(UnitPlanView { id, steps });
            }
        }
        plans
    }

    /// The viewer's paused factories and sites, in `SimId` order.
    pub(in crate::sim) fn paused_for(&self, team: Team) -> Vec<SimId> {
        self.units
            .iter()
            .filter(|&&(_, entity)| self.ecs.get::<&Paused>(entity).is_ok() && self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == team))
            .map(|&(id, _)| id)
            .collect()
    }

    /// The viewer's units with orders waiting, in `SimId` order. A unit that is not a builder
    /// shows its current walk first, so that it can be removed like any other.
    pub(in crate::sim) fn build_queues_for(&self, team: Team) -> Vec<BuildQueueView> {
        let on_team = |entity: hecs::Entity| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == team);
        let mut queues: Vec<BuildQueueView> = self
            .builders
            .iter()
            .filter(|(_, entity)| on_team(*entity))
            .filter_map(|&(id, entity)| {
                let builder = self.ecs.get::<&Builder>(entity).ok()?;
                (!builder.tasks.is_empty()).then(|| BuildQueueView { id, tasks: builder.tasks.clone() })
            })
            .collect();
        for &(id, entity) in self.order_queues.iter().filter(|(_, entity)| on_team(*entity)) {
            let current = *self.ecs.get::<&Order>(entity).expect("units have orders");
            let waiting = self.ecs.get::<&OrderQueue>(entity).expect("queue list only holds queues");
            let walking = (current.kind != OrderKind::Idle).then_some(BuildTask::Walk { order: current, started: true });
            let tasks = walking.into_iter().chain(waiting.0.iter().map(|order| BuildTask::Walk { order: *order, started: false })).collect();
            queues.push(BuildQueueView { id, tasks });
        }
        queues.sort_unstable_by_key(|queue| queue.id);
        queues
    }

    /// The viewer's orders that can still be moved. Patrols repeat on their own, attacks and
    /// follow orders go wherever their target goes, and a site that has started stays put.
    pub(in crate::sim) fn order_stops_for(&self, team: Team) -> Vec<OrderStopView> {
        let mut stops = Vec::new();
        for &(id, entity) in &self.units {
            let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
            if stats.team != team || stats.is_structure || self.ecs.get::<&Patrol>(entity).is_ok() {
                continue;
            }
            // Only a walk to a place can be moved: an attack, queued or not, goes where its
            // target goes, and shown with the others it read as a move to the player.
            let movable = |order: &Order| matches!(order.kind, OrderKind::Move | OrderKind::AttackMove) && !self.flow_field.is_following(order.route);
            let mut add = |task: BuildTask| {
                if let BuildTask::Walk { order, .. } = task {
                    if !movable(&order) {
                        return;
                    }
                }
                if let Some(step) = self.task_step(&task) {
                    stops.push(OrderStopView { unit: id, task, position: [step.x, step.y, step.z] });
                }
            };
            let tasks = self.ecs.get::<&Builder>(entity).map_or(0, |builder| builder.tasks.len());
            if let Ok(builder) = self.ecs.get::<&Builder>(entity) {
                for task in &builder.tasks {
                    if matches!(task, BuildTask::Walk { .. } | BuildTask::Build { site: None, .. }) {
                        add(*task);
                    }
                }
            }
            let order = *self.ecs.get::<&Order>(entity).expect("units have orders");
            // A builder's route only leads to its first task, which is already listed.
            if tasks == 0 && order.kind != OrderKind::Idle {
                add(BuildTask::Walk { order, started: true });
            }
            if let Ok(queue) = self.ecs.get::<&OrderQueue>(entity) {
                for order in &queue.0 {
                    add(BuildTask::Walk { order: *order, started: false });
                }
            }
        }
        stops
    }

    /// What the viewer's structures and commander make and spend, in tenths per second.
    pub(in crate::sim) fn rates_for(&self, team: Team) -> Vec<UnitRatesView> {
        let tenths_per_second = |per_tick: Res| (per_tick * TICKS_PER_SECOND * 10).round().to_num::<i32>();
        let mut rates: Vec<UnitRatesView> = self
            .finished_earners(team)
            .filter_map(|(id, entity)| {
                let efficiency = self.economies[self.ecs.get::<&UnitStats>(entity).ok()?.owner.index()].extractor_efficiency;
                let unit = self.blueprints.get(self.ecs.get::<&Blueprinted>(entity).ok()?.0);
                let adjacency = self.ecs.get::<&Adjacency>(entity).map_or(Adjacency::default(), |adjacency| *adjacency);
                let mut mass = Adjacency::more(unit.mass_income, adjacency.mass_output_bonus);
                // An extractor makes the share of its mass its player can power.
                if unit.mass_income > Res::ZERO && unit.upkeep > Res::ZERO {
                    mass = if self.ecs.get::<&Paused>(entity).is_ok() { Res::ZERO } else { mass * efficiency };
                }
                let spent = self.factory_spending.iter().find(|spending| spending.0 == id);
                Some(UnitRatesView {
                    id,
                    mass_income: tenths_per_second(mass),
                    energy_income: tenths_per_second(Adjacency::more(unit.energy_income, adjacency.energy_output_bonus)),
                    mass_use: spent.map_or(0, |spending| tenths_per_second(spending.1)),
                    energy_use: spent.map_or(0, |spending| tenths_per_second(spending.2)) + tenths_per_second(self.upkeep_of(entity, efficiency)),
                })
            })
            .collect();
        rates.sort_unstable_by_key(|rates| rates.id);
        rates
    }

    /// A team's finished structures, and its players' commanders: what makes resources and pays
    /// upkeep.
    fn finished_earners(&self, team: Team) -> impl Iterator<Item = (SimId, hecs::Entity)> + '_ {
        let commanders = self.commanders.iter().flatten().filter_map(|&id| self.find_unit(id).map(|(_, entity)| (id, entity)));
        self.structures
            .iter()
            .copied()
            .chain(commanders)
            .filter(move |&(_, entity)| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == team) && self.ecs.get::<&Construction>(entity).is_err())
    }

    /// The energy a unit's upkeep takes a tick: a dome that is up, running intel and a cloak, and
    /// an extractor, which pays for the `efficiency` share of its mass its team can power.
    fn upkeep_of(&self, entity: hecs::Entity, efficiency: Res) -> Res {
        let Ok(blueprinted) = self.ecs.get::<&Blueprinted>(entity) else {
            return Res::ZERO;
        };
        let unit = self.blueprints.get(blueprinted.0);
        let adjacency = self.ecs.get::<&Adjacency>(entity).map_or(Adjacency::default(), |adjacency| *adjacency);
        let paused = self.ecs.get::<&Paused>(entity).is_ok();
        let extractor = self.extractor_upkeep(entity, efficiency);
        // A dome that is up costs its upkeep, less the discount from neighbors.
        let shield = self.ecs.get::<&Shield>(entity).ok().filter(|shield| shield.is_up() && !paused).map_or(Res::ZERO, |shield| Adjacency::less(shield.upkeep, adjacency.upkeep_discount));
        // So does running intel, and a cloak.
        let intel = self.ecs.get::<&Intel>(entity).ok().map_or(Res::ZERO, |intel| {
            let running = if intel.running { Adjacency::less(unit.upkeep, adjacency.upkeep_discount) } else { Res::ZERO };
            running + if intel.cloaked { unit.cloak_upkeep.unwrap_or(Res::ZERO) } else { Res::ZERO }
        });
        extractor + shield + intel
    }

    /// What each of a team's units would spend this tick at full speed, in tenths a second: its
    /// share of each job it puts build power into, by how much of the job's power is its, and the
    /// upkeep it paid for its shield, intel, cloak, stealth, jamming, or a teleport, mobile units'
    /// as well as structures', and an extractor's in full. Units spending nothing are left out.
    pub(in crate::sim) fn spending_for(&self, team: Team) -> Vec<UnitSpendingView> {
        let tenths_per_second = |per_tick: Res| i64::from((per_tick * TICKS_PER_SECOND * 10).round().to_num::<i32>());
        let mut by_unit: BTreeMap<SimId, (i64, i64)> = BTreeMap::new();
        for &(target, kind, source, power) in &self.work_sources {
            let Some((_, entity)) = self.find_unit(source) else { continue };
            if self.ecs.get::<&UnitStats>(entity).map_or(true, |stats| stats.team != team) {
                continue;
            }
            let Ok(at) = self.work_demand.binary_search_by(|job| (job.0, job.1).cmp(&(target, kind))) else { continue };
            let (_, _, mass, energy, total) = self.work_demand[at];
            if total <= Fp::ZERO {
                continue;
            }
            let share = |amount: Res| tenths_per_second(amount) * i64::from(power.to_bits()) / i64::from(total.to_bits());
            let spent = by_unit.entry(source).or_default();
            spent.0 += share(mass);
            spent.1 += share(energy);
        }
        // Until 2026-11-20 only structures' and the commander's upkeep was counted here, so mobile
        // shields and cloaks spent energy the list did not show.
        let mut paid: BTreeMap<SimId, Res> = BTreeMap::new();
        for &(id, cost) in &self.upkeep_paid {
            *paid.entry(id).or_insert(Res::ZERO) += cost;
        }
        for (id, cost) in paid {
            let ours = self.find_unit(id).is_some_and(|(_, entity)| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == team));
            if ours {
                by_unit.entry(id).or_default().1 += tenths_per_second(cost);
            }
        }
        for (id, entity) in self.finished_earners(team) {
            let upkeep = tenths_per_second(self.extractor_upkeep(entity, Res::ONE));
            if upkeep > 0 {
                by_unit.entry(id).or_default().1 += upkeep;
            }
        }
        by_unit
            .into_iter()
            .filter(|&(_, (mass, energy))| mass > 0 || energy > 0)
            .map(|(id, (mass, energy))| UnitSpendingView { id, mass: i32::try_from(mass).unwrap_or(i32::MAX), energy: i32::try_from(energy).unwrap_or(i32::MAX) })
            .collect()
    }

    /// A team's mobile builders with nothing to do: no order, no work, nothing queued, not on
    /// patrol, and not carried or still leaving their factory. Only that player's own, as
    /// allies' are not theirs to order. Not the commander, which the quick
    /// select bar has a square of its own for.
    pub(in crate::sim) fn idle_engineers(&self, player: PlayerId) -> Vec<SimId> {
        let mut idle: Vec<SimId> = self
            .builders
            .iter()
            .filter(|&&(_, entity)| {
                self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.owner == player && !stats.is_structure)
                    && self.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| !self.blueprints.get(unit.0).is_commander())
                    && self.ecs.get::<&Builder>(entity).is_ok_and(|builder| builder.tasks.is_empty())
                    && self.ecs.get::<&Order>(entity).is_ok_and(|order| order.kind == OrderKind::Idle)
                    && self.ecs.get::<&OrderQueue>(entity).map_or(true, |queue| queue.0.is_empty())
                    && self.ecs.get::<&Patrol>(entity).is_err()
                    && self.ecs.get::<&Construction>(entity).is_err()
                    && self.ecs.get::<&super::super::components::Carried>(entity).is_err()
                    && self.ecs.get::<&super::super::components::LeavingFactory>(entity).is_err()
            })
            .map(|&(id, _)| id)
            .collect();
        idle.sort_unstable();
        idle
    }

    /// Whether a factory helps others that all help each other, with nothing queued by any of them:
    /// none of them is at the head of the row, to count as the idle one.
    fn helps_in_an_idle_ring(&self, entity: hecs::Entity) -> bool {
        let chain = self.helped_factories(entity);
        let waits = |&helped: &hecs::Entity| self.ecs.get::<&Factory>(helped).is_ok_and(|factory| factory.queue.is_empty() && factory.assisting.is_some());
        !chain.is_empty() && chain.iter().all(waits)
    }

    /// A player's finished factories with nothing queued and no other factory to help, and those that
    /// only help each other with nothing queued by any. A missile
    /// launcher is not one: with nothing queued, it is ready with what it has. An
    /// ally's idle factory is not theirs to fill.
    pub(in crate::sim) fn idle_factories(&self, player: PlayerId) -> Vec<SimId> {
        let makes_units = |entity: hecs::Entity| {
            self.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| self.blueprints.get(unit.0).builds.iter().any(|&item| self.blueprints.get(item).class != UnitClass::Ammo))
        };
        let mut idle: Vec<SimId> = self
            .factories
            .iter()
            .filter(|&&(_, entity)| {
                self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.owner == player)
                    && self.ecs.get::<&Construction>(entity).is_err()
                    && makes_units(entity)
                    && self.ecs.get::<&Factory>(entity).is_ok_and(|factory| factory.queue.is_empty() && (factory.assisting.is_none() || self.helps_in_an_idle_ring(entity)))
            })
            .map(|&(id, _)| id)
            .collect();
        idle.sort_unstable();
        idle
    }

    /// This tick's work, limited to what `seen` allows. A team with nothing to spend is
    /// not building anything, however hard its builders are trying.
    pub(in crate::sim) fn work_link_views(&self, seen: impl Fn(Team, i32, i32) -> bool) -> Vec<WorkLinkView> {
        if self.match_result.is_some() {
            return Vec::new();
        }
        self.work_links
            .iter()
            .filter_map(|link| {
                let (_, builder) = self.find_unit(link.builder)?;
                let stats = *self.ecs.get::<&UnitStats>(builder).ok()?;
                let (owner, team) = (stats.owner, stats.team);
                if !link.reclaim && self.economies[owner.index()].satisfaction == Res::ZERO {
                    return None;
                }
                let (place, z) = if link.reclaim && self.find_unit(link.target).is_none() {
                    let index = self.wrecks.binary_search_by_key(&link.target, |wreck| wreck.0).ok()?;
                    let wreck_entity = self.wrecks[index].1;
                    let wreck = *self.ecs.get::<&Wreck>(wreck_entity).ok()?;
                    (wreck.position, self.wreck_height(wreck_entity, &wreck))
                } else {
                    let (_, target) = self.find_unit(link.target)?;
                    let radius = self.ecs.get::<&UnitStats>(target).ok()?.radius;
                    let place = self.ecs.get::<&Position>(target).ok()?.0.xy();
                    (place, self.terrain.height_at(place) + radius / 2)
                };
                let here = self.ecs.get::<&Position>(builder).ok()?.0;
                let (x, y) = (place.x.to_bits(), place.y.to_bits());
                if !seen(team, here.x.to_bits(), here.y.to_bits()) || !seen(team, x, y) {
                    return None;
                }
                Some(WorkLinkView { builder: link.builder, target: [x, y, z.to_bits()], reclaim: link.reclaim })
            })
            .collect()
    }

    fn order_step(&self, order: &Order) -> Option<PlanStep> {
        let goal = order.slot.or_else(|| self.flow_field.goal(order.route))?;
        let kind = match order.kind {
            OrderKind::AttackMove => PlanStepKind::AttackMove,
            // An attack on a unit follows it. One that does not is aimed at the ground.
            OrderKind::Attack if self.flow_field.is_following(order.route) => PlanStepKind::Attack,
            OrderKind::Attack => PlanStepKind::AttackGround,
            OrderKind::Move | OrderKind::Idle => PlanStepKind::Move,
            OrderKind::Refit => PlanStepKind::Support,
        };
        Some(self.plan_step(kind, goal, 0))
    }

    fn plan_step(&self, kind: PlanStepKind, point: Vec2Fp, pending_width: i32) -> PlanStep {
        PlanStep {
            kind,
            x: point.x.to_bits(),
            y: point.y.to_bits(),
            z: self.terrain.height_at(point).to_bits(),
            pending_width,
        }
    }

    fn task_step(&self, task: &BuildTask) -> Option<PlanStep> {
        let unit_point = |target: SimId| {
            let (_, entity) = self.find_unit(target)?;
            Some(self.ecs.get::<&Position>(entity).ok()?.0.xy())
        };
        match *task {
            BuildTask::Build { blueprint, cell_x, cell_y, site } => {
                let size = u32::from(self.blueprints.get(blueprint).footprint);
                let width = if site.is_none() { fp_int(size as i32 * TERRAIN_CELL_UNITS).to_bits() } else { 0 };
                Some(self.plan_step(PlanStepKind::Build, cell_center(cell_x, cell_y, size), width))
            }
            BuildTask::Assist { target } | BuildTask::Repair { target } | BuildTask::Capture { target } | BuildTask::Finish { target, .. } => {
                Some(self.plan_step(PlanStepKind::Support, unit_point(target)?, 0))
            }
            BuildTask::Walk { order, .. } => self.order_step(&order),
            BuildTask::Reclaim { target } => {
                if let Some(point) = unit_point(target) {
                    return Some(self.plan_step(PlanStepKind::Support, point, 0));
                }
                let index = self.wrecks.binary_search_by_key(&target, |wreck| wreck.0).ok()?;
                let position = self.ecs.get::<&Wreck>(self.wrecks[index].1).ok()?.position;
                Some(self.plan_step(PlanStepKind::Support, position, 0))
            }
        }
    }
}
