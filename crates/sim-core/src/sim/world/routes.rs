//! Where a group goes: a route and a spot for each member, formations keeping together on the way,
//! and the places new units take at a rally point.

use super::*;

const SLOT_EXTRA_TICKS: i64 = 40;
/// How many times the straight line to its spot a unit's own way round to it may take.
const SPOT_DETOUR: i64 = 6;
/// A formation on an attack-move halts for a fight, but no longer than this once its fire does no
/// harm, in ticks. Longer than it takes to bring a shield down.
const VAIN_FIGHT_TICKS: u32 = 600;
/// A rally point's grid is this many spots wide, and holds this many in all.
const RALLY_COLUMNS: i32 = 5;
const RALLY_SPOTS: i32 = RALLY_COLUMNS * 16;
/// The gap between a rally grid's spots, in halves of the unit's radius: wider than a group
/// order's, so that a unit walking to its spot passes those already standing without shoving
/// them off theirs.
const RALLY_SPACING_RADII: i32 = 6;
/// How long a formation waits for members that have fallen behind, before going on without them.
const FORMATION_PATIENCE_TICKS: u32 = 100;

impl SimWorld {
    /// Whether a unit is on, or is waiting to start, an order on this route.
    pub(super) fn holds_route(&self, id: SimId, route: u32) -> bool {
        let Some((_, entity)) = self.find_unit(id) else {
            return false;
        };
        let in_tasks = self
            .ecs
            .get::<&Builder>(entity)
            .is_ok_and(|builder| builder.tasks.iter().any(|task| matches!(task, BuildTask::Walk { order, .. } if order.route == route)));
        let in_queue = self.ecs.get::<&OrderQueue>(entity).is_ok_and(|queue| queue.0.iter().any(|order| order.route == route));
        let order = *self.ecs.get::<&Order>(entity).expect("units have orders");
        in_tasks || in_queue || (order.kind != OrderKind::Idle && order.route == route)
    }

    pub(in crate::sim) fn assign_route(&mut self, units: &[SimId], kind: OrderKind, goal: Vec2Fp, follow: Option<SimId>) {
        for (id, order) in self.plan_orders(units, kind, goal, follow, false, false) {
            self.set_order(id, order);
        }
    }

    /// Works out a group's route and each unit's order, without giving them yet. Each order
    /// holds one reference to the route. With `from_planned_end`, a formation is lined up from
    /// where units will be after what they are already doing, instead of from where they are.
    /// With `travel`, a group of two or more also keeps that formation on the way.
    pub(in crate::sim) fn plan_orders(
        &mut self,
        units: &[SimId],
        kind: OrderKind,
        goal: Vec2Fp,
        follow: Option<SimId>,
        from_planned_end: bool,
        travel: bool,
    ) -> Vec<(SimId, Order)> {
        // A group the player gave a facing to stands in one grid at the goal, however its kinds
        // and widths split it below into routes of their own, rather than in a grid for each
        // part, all centered on the goal and over each other.
        if self.order_grid.is_none() && follow.is_none() && matches!(kind, OrderKind::Move | OrderKind::AttackMove) {
            if let Some(facing) = self.order_facing {
                let mut seen = BTreeSet::new();
                let mut largest = 0;
                let mut walkers = Vec::new();
                for &id in units {
                    let Some((_, entity)) = self.find_unit(id) else { continue };
                    let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
                    if stats.move_class == MoveClass::Air || stats.is_structure || !seen.insert(id) {
                        continue;
                    }
                    largest = largest.max(self.room_of(entity, stats.radius).to_bits());
                    let here = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
                    walkers.push((id, if from_planned_end { self.planned_end(entity, here) } else { here }));
                }
                if walkers.len() >= 2 {
                    let spacing = Fp::from_bits(largest * FORMATION_SPACING_RADII / 2);
                    let mut formation = plan_formation_facing(&walkers, goal, spacing, Some(facing));
                    // Sorted by id, for looking each unit up.
                    let mut slots: Vec<(SimId, Vec2Fp)> = walkers.iter().map(|walker| walker.0).zip(formation.slots.iter().copied()).collect();
                    slots.sort_unstable_by_key(|slot| slot.0);
                    formation.slots = slots.iter().map(|slot| slot.1).collect();
                    self.order_grid = Some((formation, spacing, slots.into_iter().map(|slot| slot.0).collect()));
                }
            }
        }
        // Ships path over the water, hovercraft and seabed walkers over land and water, and
        // everything else over the land, so a group of several kinds gets a route for each.
        let family = |world: &Self, id: SimId| {
            world.find_unit(id).map_or(MoveClass::Land, |(_, entity)| match world.ecs.get::<&UnitStats>(entity).map_or(MoveClass::Land, |stats| stats.move_class) {
                MoveClass::Naval | MoveClass::Submarine => MoveClass::Naval,
                // Without water, amphibians go the way land units do, together with them.
                MoveClass::Hover | MoveClass::Seabed if world.terrain.has_water() => MoveClass::Hover,
                MoveClass::Hover | MoveClass::Seabed | MoveClass::Land | MoveClass::Air => MoveClass::Land,
            })
        };
        let families: Vec<MoveClass> = units.iter().map(|&id| family(self, id)).collect();
        let class = families.first().copied().unwrap_or(MoveClass::Land);
        if families.iter().any(|&other| other != class) {
            let mut orders = Vec::new();
            for wanted in [MoveClass::Land, MoveClass::Hover, MoveClass::Naval] {
                let group: Vec<SimId> = units.iter().zip(&families).filter(|&(_, &found)| found == wanted).map(|(&id, _)| id).collect();
                if !group.is_empty() {
                    orders.extend(self.plan_orders(&group, kind, goal, follow, from_planned_end, travel));
                }
            }
            return orders;
        }
        // Units wider than the widest ship path with room round them (`clearance_for_radius`),
        // so a group with some gets a route for each width, narrowest first, and no unit is held
        // to a wider unit's way round.
        let clearance_of = |world: &Self, id: SimId| {
            world.find_unit(id).map_or(0, |(_, entity)| {
                world.ecs.get::<&UnitStats>(entity).map_or(0, |stats| {
                    if stats.move_class == MoveClass::Air || stats.is_structure {
                        0
                    } else {
                        crate::sim::flowfield::clearance_for_radius(stats.radius)
                    }
                })
            })
        };
        let clearances: Vec<u8> = units.iter().map(|&id| clearance_of(self, id)).collect();
        let clearance = clearances.first().copied().unwrap_or(0);
        if clearances.iter().any(|&other| other != clearance) {
            let widths: BTreeSet<u8> = clearances.iter().copied().collect();
            let mut orders = Vec::new();
            for wanted in widths {
                let group: Vec<SimId> = units.iter().zip(&clearances).filter(|&(_, &found)| found == wanted).map(|(&id, _)| id).collect();
                orders.extend(self.plan_orders(&group, kind, goal, follow, from_planned_end, travel));
            }
            return orders;
        }
        // On a formation move, aircraft keep a formation of their own in the air, on a route of
        // their own, and the units on the ground keep theirs: they could not keep one grid, as
        // aircraft fly straight to the goal and over whatever is in the way.
        if travel && follow.is_none() && matches!(kind, OrderKind::Move | OrderKind::AttackMove) {
            let flies = |world: &Self, id: SimId| world.find_unit(id).is_some_and(|(_, entity)| world.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.move_class == MoveClass::Air));
            let aloft: Vec<SimId> = units.iter().copied().filter(|&id| flies(self, id)).collect();
            if !aloft.is_empty() && aloft.len() < units.len() {
                let grounded: Vec<SimId> = units.iter().copied().filter(|&id| !flies(self, id)).collect();
                let mut orders = self.plan_orders(&grounded, kind, goal, follow, from_planned_end, travel);
                orders.extend(self.plan_orders(&aloft, kind, goal, follow, from_planned_end, travel));
                return orders;
            }
        }
        // Keeps the order given, because units take their orders in that order.
        let mut seen = BTreeSet::new();
        let mut members = Vec::with_capacity(units.len());
        let mut walkers = Vec::with_capacity(units.len());
        let mut largest_radius = 0;
        let mut fliers = Vec::new();
        // Each one's top and slowest speeds, for a flight that keeps formation.
        let mut flier_speeds = Vec::new();
        let mut largest_flier = 0;
        // Whose units they are, whose share of the field builds their route draws on.
        let mut owner = 0;
        for &id in units {
            if let Some((_, entity)) = self.find_unit(id) {
                if !seen.insert(id) {
                    continue;
                }
                members.push(id);
                let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
                if members.len() == 1 {
                    owner = stats.owner.index();
                }
                largest_radius = largest_radius.max(self.room_of(entity, stats.radius).to_bits());
                // Aircraft fly straight to their own spots, and keep no formation on the way,
                // except on a formation move.
                if stats.move_class == MoveClass::Air {
                    largest_flier = largest_flier.max(self.room_of(entity, stats.radius).to_bits());
                    fliers.push((id, self.ecs.get::<&Position>(entity).expect("units have positions").0.xy()));
                    let floor = self.ecs.get::<&Flight>(entity).map_or(stats.max_speed, |flight| flight.min_speed);
                    flier_speeds.push((stats.max_speed, floor));
                } else if !stats.is_structure {
                    let here = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
                    let start = if from_planned_end { self.planned_end(entity, here) } else { here };
                    walkers.push((id, start, stats.max_speed));
                }
            }
        }
        if members.is_empty() {
            return Vec::new();
        }
        let goal = match walkers.first() {
            Some(&(_, start, _)) if follow.is_none() && matches!(kind, OrderKind::Move | OrderKind::AttackMove) => self.goal_outside_pockets(class, clearance, start, goal),
            _ => goal,
        };
        // Large groups stop further out, because they cannot all fit at the goal.
        let spread = (members.len() as u64).isqrt().max(1) as i64;
        let mut arrive_radius = Fp::from_bits((i64::from(largest_radius) * spread * 6 / 5) as i32);

        // Following means staying beside the unit, not pushing against it.
        if let (OrderKind::Move, Some((_, target))) = (kind, follow.and_then(|target| self.find_unit(target))) {
            let target_radius = self.ecs.get::<&UnitStats>(target).expect("units have stats").radius;
            arrive_radius += target_radius + Fp::from_bits(largest_radius.saturating_mul(2));
        }

        // The way the player dragged for the group to face there (`SimCommand::Faced`).
        let facing = self.order_facing.filter(|_| follow.is_none() && matches!(kind, OrderKind::Move | OrderKind::AttackMove));
        // A group ordered to a place ends up in a formation there.
        let mut slots: Vec<(SimId, Vec2Fp, u32)> = Vec::new();
        let mut keep_formation = None;
        // Given a facing, the part of the group's one grid that this part stands in.
        let shared = self.order_grid.as_ref().filter(|_| facing.is_some() && !walkers.is_empty()).map(|(grid, spacing, ids)| {
            let slots = walkers.iter().map(|walker| ids.binary_search(&walker.0).map_or(goal, |index| grid.slots[index])).collect();
            (super::super::formation::Formation { slots, ..grid.clone() }, *spacing)
        });
        if let Some((formation, spacing)) = shared.or_else(|| {
            (follow.is_none() && matches!(kind, OrderKind::Move | OrderKind::AttackMove) && walkers.len() >= 2).then(|| {
                let positions: Vec<(SimId, Vec2Fp)> = walkers.iter().map(|&(id, position, _)| (id, position)).collect();
                let spacing = Fp::from_bits(largest_radius * FORMATION_SPACING_RADII / 2);
                (plan_formation_facing(&positions, goal, spacing, facing), spacing)
            })
        }) {
            arrive_radius = formation.approach_radius;
            if travel && walkers.len() >= 2 {
                keep_formation = Some(Travel::plan(&walkers, &formation, goal, spacing));
            }
            for (&(id, _, speed), &slot) in walkers.iter().zip(&formation.slots) {
                // A wide unit's spot has room round it for its hull, as its route's end does.
                let mut slot = self.nearest_open_point(slot, class);
                if clearance > 0 {
                    slot = self.flow_field.nearest_fit(class, clearance, &self.terrain, slot).unwrap_or(slot);
                }
                // Time to cross the whole approach twice, plus a margin for crowding.
                let crossing = i64::from(arrive_radius.to_bits()) * 4 / i64::from(speed.to_bits().max(1));
                slots.push((id, slot, (crossing + SLOT_EXTRA_TICKS).min(i64::from(u32::MAX)) as u32));
            }
        }
        // Aircraft moved to a place together land in a grid there, of their own, each on its own
        // spot (the design owner, 2026-11-27). They fly to it straight from wherever they are,
        // so that they cross paths only as their ways there happen to. An attack-move sweeps to
        // its goal, and each lands on the nearest free spot after.
        //
        // On a formation move they keep that grid on the way there too, as a group on the ground
        // does (the design owner, 2026-12-05): it moves with them at the pace of the slowest, and
        // they land on it, an attack-move's too, where it stands at the goal.
        let flight_formation = travel && walkers.is_empty() && matches!(kind, OrderKind::Move | OrderKind::AttackMove);
        if follow.is_none() && (kind == OrderKind::Move || flight_formation) && fliers.len() >= 2 {
            let spacing = Fp::from_bits(largest_flier.saturating_mul(AIR_FORMATION_SPACING_RADII));
            let formation = plan_formation_facing(&fliers, goal, spacing, facing);
            for (&(id, _), &slot) in fliers.iter().zip(&formation.slots) {
                slots.push((id, slot, 0));
            }
            if flight_formation {
                let members: Vec<(SimId, Vec2Fp, Fp, Fp)> = fliers.iter().zip(&flier_speeds).map(|(&(id, at), &(top, floor))| (id, at, top, floor)).collect();
                let flight = Travel::plan_aloft(&members, &formation, goal, spacing);
                if flight.members.len() >= 2 {
                    arrive_radius = arrive_radius.max(formation.approach_radius);
                    keep_formation = Some(flight);
                }
            }
        }
        let route = self.flow_field.create_route_for(class, clearance, &self.terrain, self.current_tick, goal, members.len() as u32, arrive_radius, follow, owner).or_else(|| {
            // Aircraft alone fly straight to the goal, so they go even where no land unit could
            // route to it, over a sea with no land at all (2026-11-24: they once ignored orders
            // there, on the balance harness's open sea).
            walkers.is_empty().then(|| self.flow_field.create_air_route(&self.terrain, self.current_tick, goal, members.len() as u32, arrive_radius, follow, owner))
        });
        let Some(route) = route else {
            return Vec::new();
        };
        if let Some(travel) = keep_formation {
            self.formations.insert(route, travel);
        }
        slots.sort_unstable_by_key(|slot| slot.0);
        let route_goal = self.flow_field.goal(route).unwrap_or(goal);
        members
            .into_iter()
            .map(|id| {
                let (slot, slot_ticks) = slots
                    .binary_search_by_key(&id, |slot| slot.0)
                    .map_or((None, 0), |index| (Some(slots[index].1), slots[index].2));
                // Whether it can walk straight there, from the start, rather than only once it
                // next looks (step_movement).
                let direct = follow.is_none()
                    && self.find_unit(id).is_some_and(|(_, entity)| {
                        let (Ok(position), Ok(stats)) = (self.ecs.get::<&Position>(entity), self.ecs.get::<&UnitStats>(entity)) else {
                            return false;
                        };
                        let passable = |point: Vec2Fp| self.terrain.passable_for(stats.move_class, point);
                        straight_way_is_clear(&passable, position.0.xy(), route_goal, stats.radius)
                    });
                (id, Order { kind, route, slot, slot_ticks, settles: false, direct, face: facing })
            })
            .collect()
    }

    /// How much room a unit is given to stand in (`Blueprint::room`), or its radius without a blueprint.
    pub(super) fn room_of(&self, entity: hecs::Entity, radius: Fp) -> Fp {
        self.ecs.get::<&super::super::components::Blueprinted>(entity).map_or(radius, |blueprint| self.blueprints.get(blueprint.0).room)
    }

    /// Sends a unit just out of its factory to the rally point, to a spot of its own in a neat
    /// grid there: the first free spot, in a fixed order, that no unit already stands on or is
    /// walking to. Without one, each unit made for the same point would try to stand on it,
    /// and they would push into each other until the crowd settled them in a blob.
    ///
    /// The grid faces the way out of the factory. Its front row is centered on the rally point
    /// and filled from the middle out, and each row after it lies a spacing further back toward
    /// the factory, so that units walking to a later row do not cross an earlier one.
    pub(super) fn send_to_rally(&mut self, id: SimId, entity: hecs::Entity, exit: Vec2Fp, rally: Vec2Fp) {
        let (here, radius, speed, class, owner) = {
            let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
            let here = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
            (here, stats.radius, stats.max_speed, stats.move_class, stats.owner)
        };
        let rally = self.goal_outside_pockets(class, crate::sim::flowfield::clearance_for_radius(radius), here, rally);
        let room = self.room_of(entity, radius);
        let Some(slot) = self.free_rally_spot(id, exit, rally, room, class, owner, false) else {
            self.assign_route(&[id], OrderKind::Move, rally, None);
            return;
        };
        // It leaves the shared route for its own spot once it is as close to the rally point as
        // the spot is, with room to spare, as a member of a group order does.
        let spacing = Fp::from_bits(room.to_bits() * RALLY_SPACING_RADII / 2);
        let arrive_radius = sqrt_wide(rally.distance_squared(&slot)) + spacing * 4;
        let route = self.flow_field.create_route_for(class, crate::sim::flowfield::clearance_for_radius(radius), &self.terrain, self.current_tick, rally, 1, arrive_radius, None, owner.index());
        let Some(route) = route else {
            return;
        };
        // Its time runs from the start, not from when it reaches the rally point: a unit that
        // cannot get there, such as one hemmed in by structures built round its factory's door,
        // stops once it is up, rather than stand pushing for the rest of the match.
        let trip = sqrt_wide(here.distance_squared(&slot)) + arrive_radius;
        let crossing = i64::from(trip.to_bits()) * 4 / i64::from(speed.to_bits().max(1));
        let slot_ticks = (crossing + SLOT_EXTRA_TICKS).min(i64::from(u32::MAX)) as u32;
        let passable = |point: Vec2Fp| self.terrain.passable_for(class, point);
        let direct = straight_way_is_clear(&passable, here, self.flow_field.goal(route).unwrap_or(rally), radius);
        self.set_order(id, Order { kind: OrderKind::Move, route, slot: Some(slot), slot_ticks, settles: true, direct, face: None });
    }

    /// Sends a unit just out of its factory through the stops of its rally, to a spot of its own
    /// round the last (`free_rally_spot`), or to patrol the points that end it: from the stop
    /// before them, or with only one point and no stop, from the factory's door, as there is
    /// nowhere else to patrol from.
    pub(in crate::sim) fn send_along_rally(&mut self, id: SimId, exit: Vec2Fp, stops: &[RallyStop]) {
        let Some((_, entity)) = self.find_unit(id) else {
            return;
        };
        let patrol_from = stops.iter().position(|stop| stop.kind == RallyKind::Patrol).unwrap_or(stops.len());
        let (stops, patrol) = stops.split_at(patrol_from);
        let (radius, speed, class, owner) = {
            let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
            (stats.radius, stats.max_speed, stats.move_class, stats.owner)
        };
        let mut from = exit;
        let mut ordered = false;
        for (index, stop) in stops.iter().enumerate() {
            let kind = if stop.kind == RallyKind::Attack { OrderKind::AttackMove } else { OrderKind::Move };
            let Some((_, mut order)) = self.plan_orders(&[id], kind, stop.point, None, false, false).pop() else {
                continue;
            };
            let last = index + 1 == stops.len() && patrol.is_empty();
            if let Some(slot) = (last && class != MoveClass::Air).then(|| self.free_rally_spot(id, from, stop.point, self.room_of(entity, radius), class, owner, true)).flatten() {
                // Time to walk from the stop's edge to the spot, as in a group's formation.
                let trip = sqrt_wide(stop.point.distance_squared(&slot)) + radius * 6;
                let crossing = i64::from(trip.to_bits()) * 4 / i64::from(speed.to_bits().max(1));
                (order.slot, order.slot_ticks) = (Some(slot), (crossing + SLOT_EXTRA_TICKS).min(i64::from(u32::MAX)) as u32);
            }
            if ordered {
                self.enqueue_order(id, order);
            } else {
                self.set_order(id, order);
            }
            (from, ordered) = (stop.point, true);
        }
        if !patrol.is_empty() {
            let start = (ordered || patrol.len() == 1).then_some(from);
            let points = start.into_iter().chain(patrol.iter().map(|stop| stop.point)).collect();
            self.apply_production_command(&SimCommand::Patrol { units: vec![id], points, queued: ordered });
        }
    }

    /// Sends a builder to its post round a structure it helps (`Builder::post`), to stop dead on
    /// it, as a unit does at its spot in a rally grid.
    pub(in crate::sim) fn send_to_post(&mut self, id: SimId, entity: hecs::Entity, post: Vec2Fp) {
        let (here, radius, speed, class, owner) = {
            let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
            let here = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
            (here, stats.radius, stats.max_speed, stats.move_class, stats.owner)
        };
        let arrive_radius = radius * 6;
        let route = self.flow_field.create_route_for(class, crate::sim::flowfield::clearance_for_radius(radius), &self.terrain, self.current_tick, post, 1, arrive_radius, None, owner.index());
        let Some(route) = route else {
            self.assign_route(&[id], OrderKind::Move, post, None);
            return;
        };
        let trip = sqrt_wide(here.distance_squared(&post)) + arrive_radius;
        let crossing = i64::from(trip.to_bits()) * 4 / i64::from(speed.to_bits().max(1));
        let slot_ticks = (crossing + SLOT_EXTRA_TICKS).min(i64::from(u32::MAX)) as u32;
        let passable = |point: Vec2Fp| self.terrain.passable_for(class, point);
        let direct = straight_way_is_clear(&passable, here, self.flow_field.goal(route).unwrap_or(post), radius);
        self.set_order(id, Order { kind: OrderKind::Move, route, slot: Some(post), slot_ticks, settles: true, direct, face: None });
    }

    /// Gives each unit a route of its own to its spot in its group's formation. Its time runs all
    /// the way (`Order::settles`), so that a spot it cannot get to does not hold it for good.
    pub(super) fn route_to_spots(&mut self, units: Vec<(SimId, hecs::Entity)>) {
        for (id, entity) in units {
            let order = *self.ecs.get::<&Order>(entity).expect("units have orders");
            let Some(slot) = order.slot else { continue };
            let (radius, speed, class, owner) = {
                let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
                (stats.radius, stats.max_speed, stats.move_class, stats.owner)
            };
            let here = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
            let clearance = crate::sim::flowfield::clearance_for_radius(radius);
            // A structure may have gone up on its spot since it was given it.
            let mut slot = self.nearest_open_point(slot, class);
            if clearance > 0 {
                slot = self.flow_field.nearest_fit(class, clearance, &self.terrain, slot).unwrap_or(slot);
            }
            let arrive_radius = radius * 6;
            let Some(route) = self.flow_field.create_route_for(class, clearance, &self.terrain, self.current_tick, slot, 1, arrive_radius, None, owner.index()) else { continue };
            let trip = sqrt_wide(here.distance_squared(&slot)) + arrive_radius;
            let crossing = i64::from(trip.to_bits()) * SPOT_DETOUR / i64::from(speed.to_bits().max(1));
            let slot_ticks = (crossing + SLOT_EXTRA_TICKS).min(i64::from(u32::MAX)) as u32;
            let new = Order { route, slot: Some(slot), slot_ticks, settles: true, direct: false, ..order };
            // A builder's walk is among its tasks as well.
            if let Ok(mut builder) = self.ecs.get::<&mut Builder>(entity) {
                if let Some(BuildTask::Walk { order: walk, started: true }) = builder.tasks.first_mut() {
                    if walk.route == order.route {
                        *walk = new;
                    }
                }
            }
            self.set_order(id, new);
        }
    }

    /// Whether a unit on a route of its own to its spot, that has no way on, just stops where it
    /// is: it is near where it was sent already. Not a builder on its way to its work, which
    /// gives that up.
    pub(super) fn ends_short_of_its_spot(&mut self, id: SimId, entity: hecs::Entity) -> bool {
        let order = *self.ecs.get::<&Order>(entity).expect("units have orders");
        let own_route = order.settles && order.slot.is_some_and(|slot| self.flow_field.goal(order.route) == Some(slot));
        let to_work = self.ecs.get::<&Builder>(entity).is_ok_and(|builder| builder.tasks.first().is_some_and(|task| !matches!(task, BuildTask::Walk { .. })));
        if own_route && !to_work {
            self.set_order(id, Order { face: order.face, ..Order::IDLE });
        }
        own_route && !to_work
    }

    /// The first spot of a rally grid (see `send_to_rally`) that is open ground, with no unit
    /// on it and none of the owner's units on its way to it. With `queued`, nor any that will be
    /// once it has been elsewhere.
    #[allow(clippy::too_many_arguments)]
    fn free_rally_spot(&self, me: SimId, exit: Vec2Fp, rally: Vec2Fp, radius: Fp, class: MoveClass, owner: PlayerId, queued: bool) -> Option<Vec2Fp> {
        let away = (rally - exit).normalized();
        let forward = if away == Vec2Fp::ZERO { Vec2Fp::new(Fp::ZERO, Fp::ONE) } else { away };
        let right = Vec2Fp::new(forward.y, -forward.x);
        let spacing = Fp::from_bits(radius.to_bits() * RALLY_SPACING_RADII / 2);
        let spot = |index: i32| {
            let (row, column) = (index / RALLY_COLUMNS, index % RALLY_COLUMNS);
            // The middle, then one to the right, one to the left, two to the right, and so on.
            let side = if column % 2 == 1 { (column + 1) / 2 } else { -(column / 2) };
            rally + right.scaled(spacing * side) - forward.scaled(spacing * row)
        };
        let furthest = sqrt_wide(rally.distance_squared(&spot(RALLY_SPOTS - 1))) + spacing * 2;
        // Who stands, or is headed, near the grid, and how much room each needs.
        let mut taken: Vec<(Vec2Fp, Fp)> = Vec::new();
        for &(other, entity) in &self.units {
            let (Ok(stats), Ok(position), Ok(order)) = (self.ecs.get::<&UnitStats>(entity), self.ecs.get::<&Position>(entity), self.ecs.get::<&Order>(entity)) else {
                continue;
            };
            if other == me || stats.is_structure || stats.move_class == MoveClass::Air {
                continue;
            }
            let room = radius + self.room_of(entity, stats.radius);
            if let Some(slot) = order.slot.filter(|_| stats.owner == owner) {
                if within(rally, slot, furthest) {
                    taken.push((slot, room));
                }
            }
            if queued && stats.owner == owner {
                let waiting = self.ecs.get::<&OrderQueue>(entity).ok().and_then(|queue| queue.0.last().and_then(|order| order.slot));
                let tasked = self.ecs.get::<&Builder>(entity).ok().and_then(|builder| match builder.tasks.last() {
                    Some(BuildTask::Walk { order, .. }) => order.slot,
                    _ => None,
                });
                taken.extend(waiting.or(tasked).filter(|slot| within(rally, *slot, furthest)).map(|slot| (slot, room)));
            }
            let at = position.0.xy();
            if order.kind == OrderKind::Idle && within(rally, at, furthest) {
                taken.push((at, room));
            }
        }
        // Nor on a factory's apron, in the way of what comes out of it.
        let built_on = |point: Vec2Fp| {
            let (x, y) = self.terrain.unit_cell_of(point);
            self.is_built_on(x as u32, y as u32)
        };
        (0..RALLY_SPOTS).map(spot).find(|&point| {
            self.terrain.in_bounds(point)
                && !built_on(point)
                && self.terrain.passable_for(class, point)
                && taken.iter().all(|&(other, room)| !within(point, other, room))
                && !self.is_shut_in(class, point, Some(exit))
        })
    }

    /// The point itself if units of this class can be there and it is on the map, or else the
    /// nearest open cell's center.
    fn nearest_open_point(&self, point: Vec2Fp, class: MoveClass) -> Vec2Fp {
        let max = self.terrain.max_coordinate_raw();
        let inside = Vec2Fp::new(Fp::from_bits(point.x.to_bits().clamp(0, max)), Fp::from_bits(point.y.to_bits().clamp(0, max)));
        if self.terrain.passable_for(class, inside) {
            return inside;
        }
        nearest_passable_cell_for(&self.terrain, class, inside).map_or(inside, |(x, y)| {
            let center = |cell: usize| Fp::from_bits((cell as i32 * TERRAIN_CELL_UNITS + TERRAIN_CELL_UNITS / 2) << FP_FRAC_BITS);
            Vec2Fp::new(center(x), center(y))
        })
    }

    /// Moves each formation's leader along its route, unless the group should wait: for members
    /// still finishing earlier orders, for a fight on an attack-move, or for a while, for members
    /// out of place. A formation ends when fewer than two members are left on it. Returns the
    /// routes of those that wait this tick, in order.
    pub(super) fn step_formations(&mut self) -> Vec<u32> {
        let mut held = Vec::new();
        if self.formations.is_empty() {
            return held;
        }
        let tick = self.current_tick;
        let mut formations = std::mem::take(&mut self.formations);
        formations.retain(|&route, travel| {
            travel.members.retain(|member| self.holds_route(member.0, route));
            let (Some(goal), Some(approach)) = (self.flow_field.goal(route), self.flow_field.arrive_radius(route)) else {
                return false;
            };
            if travel.members.len() < 2 {
                return false;
            }
            let (mut waiting, mut lagging, mut fighting) = (0, 0, false);
            let mut targets = std::mem::take(&mut travel.targets);
            let known = targets.len();
            targets.retain(|&(target, _)| self.find_unit(target).is_some());
            let mut harmed = targets.len() < known;
            for &(id, _, _) in &travel.members {
                let (_, entity) = self.find_unit(id).expect("members hold the route, so they are alive");
                let order = *self.ecs.get::<&Order>(entity).expect("units have orders");
                let combat = self.ecs.get::<&Combat>(entity).ok().map(|combat| *combat);
                if order.route != route {
                    // A member chasing a target by route is away fighting, not still finishing
                    // an earlier order, and the group goes on without it.
                    if !combat.is_some_and(|combat| combat.chasing) {
                        waiting += 1;
                    }
                    continue;
                }
                let here = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
                let spot = travel.spot(id).expect("it is a member");
                // Near the goal, members leave for their own spots, so they are not behind.
                if !within(here, spot, travel.lag_distance) && !within(here, goal, approach) {
                    lagging += 1;
                }
                // Only a member firing at its target holds the group. One chasing a target out of
                // range would hold it for as long as the chase takes, so it catches up after.
                let firing = combat.and_then(|combat| combat.target.map(|target| (combat.range, target))).is_some_and(|(range, target)| {
                    self.find_unit(target).is_some_and(|(_, target)| {
                        let radius = self.ecs.get::<&UnitStats>(target).map_or(Fp::ZERO, |stats| stats.radius);
                        self.ecs.get::<&Position>(target).is_ok_and(|position| within(here, position.0.xy(), range + radius))
                    })
                });
                if order.kind == OrderKind::AttackMove && firing {
                    fighting = true;
                    let target = combat.and_then(|combat| combat.target).expect("it fires at one");
                    let health = self.find_unit(target).and_then(|(_, target)| self.ecs.get::<&Health>(target).ok().map(|health| health.current)).unwrap_or(Fp::ZERO);
                    match targets.binary_search_by_key(&target, |known| known.0) {
                        Ok(index) if health < targets[index].1 => {
                            targets[index].1 = health;
                            harmed = true;
                        }
                        Ok(_) => {}
                        Err(index) => targets.insert(index, (target, health)),
                    }
                }
            }
            // A fleet waited out a match for a cruiser that outranged the rest, whose every missile
            // was shot down (2026-12-31).
            travel.vain_ticks = if harmed { 0 } else if fighting { (travel.vain_ticks + 1).min(VAIN_FIGHT_TICKS) } else { travel.vain_ticks.saturating_sub(1) };
            if fighting || travel.vain_ticks > 0 {
                travel.targets = targets;
            }
            let fighting = fighting && travel.vain_ticks < VAIN_FIGHT_TICKS;
            let behind = lagging * 4 > travel.members.len();
            travel.held_ticks = if behind { travel.held_ticks.saturating_add(1) } else { 0 };
            if waiting > 0 || fighting || (behind && travel.held_ticks <= FORMATION_PATIENCE_TICKS) {
                held.push(route);
                return true;
            }
            let leader = travel.leader;
            if within(leader, goal, travel.speed) {
                travel.leader = goal;
                return true;
            }
            let direction = if travel.aloft || self.flow_field.goal_cell(route) == Some(self.terrain.unit_cell_of(leader)) {
                (goal - leader).normalized()
            } else {
                match self.flow_field.sample(route, tick, leader, &self.terrain) {
                    FlowSample::Direction(direction) => direction,
                    FlowSample::Hold => return true,
                    // Members find out for themselves, and drop the order.
                    FlowSample::Unreachable => return false,
                }
            };
            travel.leader = leader + direction.scaled(travel.speed);
            travel.heading = rotate_toward(travel.heading, direction, travel.max_turn);
            true
        });
        self.formations = formations;
        held
    }
}
