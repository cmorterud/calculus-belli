//! Air transports (GAME_SPECIFICATION.md §10): land units board one as it comes to them, ride
//! inside it off the map, and are set down together where it is sent. A unit inside is out of
//! the world's unit list, so nothing can see, target, or order it, and it neither moves nor
//! fires. It rides at its transport's position, and goes down with it.

use std::collections::BTreeMap;

use super::blueprints::{Blueprint, TransportDef, UnitClass};
use super::components::{Boarding, Builder, Carried, LeavingFactory, MoveClass, Order, OrderKind, OrderQueue, Position, SimId, Transport, UnitStats, Velocity};
use super::config::TERRAIN_CELL_UNITS;
use super::world::SimWorld;
use crate::math::fp::{fp_int, wide_mul, Fp, FpWide, Vec2Fp, Vec3Fp};

/// How far, besides the two units' radii, a unit may be from its transport to board it.
const BOARDING_REACH_UNITS: i32 = 40;

/// How often waiting transports look for boarders that cannot come to them (`fetch_boarders`).
const FETCH_TICKS: u32 = 40;

/// How near its unloading spot a transport must come to set its cargo down.
const UNLOAD_REACH_UNITS: i32 = 80;

/// How many cells out from the unloading spot cargo is set down, at most.
const UNLOAD_SPREAD_CELLS: i32 = 12;

/// Which of a transport's sizes a unit takes: T1 land units are small, T2 medium, and T3 and
/// field rigs large. Aircraft, ships, structures, and commanders cannot be carried.
pub fn transport_size(unit: &Blueprint) -> Option<usize> {
    // No transport carries an experimental (tier 4): the Heavy Transport would have lifted one as
    // a large unit (2026-12-20, the first experimental in the roster).
    let carriable = !unit.is_structure() && !unit.is_air() && unit.class != UnitClass::Commander && unit.class != UnitClass::Ammo && unit.speed > Fp::ZERO && unit.tier <= 3;
    let afloat = matches!(unit.movement, MoveClass::Naval | MoveClass::Submarine);
    if !carriable || afloat {
        return None;
    }
    Some(if unit.class == UnitClass::FieldRig { 2 } else { usize::from(unit.tier.clamp(1, 3)) - 1 })
}

/// Whether a load of `counts` units of each size, and one more of `size`, fits: each small unit
/// takes a `slots[0]`th of the room, each medium a `slots[1]`th, and each large a `slots[2]`th.
pub fn fits(def: TransportDef, counts: [u32; 3], size: usize) -> bool {
    let mut counts = counts.map(u64::from);
    counts[size] += 1;
    let [small, medium, large] = def.slots.map(u64::from);
    counts[0] * medium * large + counts[1] * small * large + counts[2] * small * medium <= small * medium * large
}

impl SimWorld {
    /// The world's lists a carried unit leaves, and goes back into when set down.
    fn carried_unit_lists(&mut self) -> [&mut Vec<(SimId, hecs::Entity)>; 18] {
        [
            &mut self.builders,
            &mut self.patrols,
            &mut self.order_queues,
            &mut self.veterans,
            &mut self.shields,
            &mut self.missile_defenses,
            &mut self.upgrading,
            &mut self.intel,
            &mut self.enhanced,
            &mut self.enhancing,
            &mut self.teleporting,
            &mut self.self_destructing,
            &mut self.being_captured,
            &mut self.submarines,
            &mut self.torpedo_defenses,
            &mut self.seabed_walkers,
            &mut self.disabled,
            &mut self.tractors,
        ]
    }

    /// How many of each size a transport is carrying.
    pub(super) fn cargo_counts(&self, transport: hecs::Entity) -> [u32; 3] {
        let mut counts = [0; 3];
        if let Ok(cargo) = self.ecs.get::<&Transport>(transport) {
            for &id in &cargo.cargo {
                let Ok(index) = self.carried.binary_search_by_key(&id, |unit| unit.0) else {
                    continue;
                };
                let entity = self.carried[index].1;
                if let Some(size) = self.ecs.get::<&super::components::Blueprinted>(entity).ok().and_then(|unit| transport_size(self.blueprints.get(unit.0))) {
                    counts[size] += 1;
                }
            }
        }
        counts
    }

    /// Whether a ferry would take this unit, just out of its factory: the transport is finished,
    /// is not on its way to set a load down, and has room for it beside what is aboard and what
    /// is already on its way to board it.
    pub(super) fn ferry_takes(&self, transport: SimId, unit: hecs::Entity) -> bool {
        let Some(transport_entity) = self.transport_entity(transport) else {
            return false;
        };
        if self.ecs.get::<&super::components::Construction>(transport_entity).is_ok() || self.ecs.get::<&Transport>(transport_entity).is_ok_and(|cargo| cargo.unload.is_some()) {
            return false;
        }
        let size_of = |entity: hecs::Entity| self.ecs.get::<&super::components::Blueprinted>(entity).ok().and_then(|unit| transport_size(self.blueprints.get(unit.0)));
        let (Some(size), Some(def)) = (size_of(unit), self.ecs.get::<&super::components::Blueprinted>(transport_entity).ok().and_then(|unit| self.blueprints.get(unit.0).transport)) else {
            return false;
        };
        let mut counts = self.cargo_counts(transport_entity);
        for &(_, entity) in &self.boarding {
            if self.ecs.get::<&Boarding>(entity).is_ok_and(|boarding| boarding.transport == transport) {
                if let Some(size) = size_of(entity) {
                    counts[size] += 1;
                }
            }
        }
        fits(def, counts, size)
    }

    fn transport_entity(&self, id: SimId) -> Option<hecs::Entity> {
        let index = self.transports.binary_search_by_key(&id, |unit| unit.0).ok()?;
        Some(self.transports[index].1)
    }

    /// Land units set off for a transport, which comes to where they are. Each gets in once it
    /// reaches the transport, while there is room. `ordered` by the player, the transport drops what
    /// it was doing, as for any order: told to while it refuelled, it stayed on its pad with its
    /// riders waiting round it, and one on patrol flew off again. A ferry coming for the next unit
    /// out of a factory refuels first.
    pub(super) fn command_load(&mut self, units: &[SimId], transport: SimId, ordered: bool) {
        let Some(transport_entity) = self.transport_entity(transport) else {
            return;
        };
        if self.ecs.get::<&super::components::Construction>(transport_entity).is_ok() {
            return;
        }
        let team = self.ecs.get::<&UnitStats>(transport_entity).expect("units have stats").team;
        let busy = |world: &Self, id: SimId| {
            [&world.upgrading, &world.enhancing, &world.teleporting, &world.self_destructing, &world.being_captured, &world.disabled]
                .iter()
                .any(|list| list.binary_search_by_key(&id, |unit| unit.0).is_ok())
        };
        let riders: Vec<SimId> = units
            .iter()
            .copied()
            .filter(|&id| {
                self.find_unit(id).is_some_and(|(_, entity)| {
                    self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == team)
                        && self.ecs.get::<&super::components::Blueprinted>(entity).is_ok_and(|unit| transport_size(self.blueprints.get(unit.0)).is_some())
                        && self.ecs.get::<&super::components::Construction>(entity).is_err()
                })
            })
            .filter(|&id| !busy(self, id))
            .collect();
        if riders.is_empty() {
            return;
        }
        let Some(transport_at) = self.unit_position(transport) else {
            return;
        };
        self.clear_unit_plans(&riders);
        // A route each: a group's way ends where all of it has room, which for a large load was
        // further out than boarding reach, so that a heavy transport took on 18 of 28 tanks and
        // the rest waited round it for good.
        for &id in &riders {
            self.assign_route(&[id], OrderKind::Move, transport_at.xy(), Some(transport));
        }
        // The transport comes to the middle of them, and settles there.
        let mut places = Vec::with_capacity(riders.len());
        for &id in &riders {
            let (_, entity) = self.find_unit(id).expect("just checked");
            places.push(self.ecs.get::<&Position>(entity).expect("units have positions").0.xy());
            let route = self.ecs.get::<&Order>(entity).expect("units have orders").route;
            let _ = self.ecs.insert_one(entity, Boarding { transport, route });
            if let Err(at) = self.boarding.binary_search_by_key(&id, |unit| unit.0) {
                self.boarding.insert(at, (id, entity));
            }
        }
        let middle = crate::math::fp::mean_about(places.into_iter(), transport_at.xy());
        if ordered {
            self.clear_unit_plans(&[transport]);
        }
        self.assign_route(&[transport], OrderKind::Move, middle, None);
        self.ecs.get::<&mut Transport>(transport_entity).expect("transport list only holds transports").gathering = true;
    }

    /// Transports fly to a spot and set down everything they carry around it.
    pub(super) fn command_unload(&mut self, transports: &[SimId], point: Vec2Fp) {
        for &id in transports {
            let Some(entity) = self.transport_entity(id) else {
                continue;
            };
            if self.ecs.get::<&Transport>(entity).is_ok_and(|transport| transport.cargo.is_empty()) {
                continue;
            }
            self.clear_unit_plans(&[id]);
            self.assign_route(&[id], OrderKind::Move, point, None);
            let route = self.ecs.get::<&Order>(entity).expect("units have orders").route;
            self.ecs.get::<&mut Transport>(entity).expect("transport list only holds transports").unload = Some((point, route));
        }
    }

    /// Boards units that have reached their transports, sets cargo down where transports have
    /// arrived, and carries what is on board along with each transport.
    pub(super) fn step_transports(&mut self) {
        if self.transports.is_empty() {
            return;
        }
        let reach = |a: Fp, b: Fp, extra: i32| a + b + fp_int(extra);

        // Boarding.
        for index in (0..self.boarding.len()).rev() {
            let (id, entity) = self.boarding[index];
            let boarding = *self.ecs.get::<&Boarding>(entity).expect("boarding list only holds boarders");
            let order = *self.ecs.get::<&Order>(entity).expect("units have orders");
            let here = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
            let radius = self.ecs.get::<&UnitStats>(entity).expect("units have stats").radius;
            let transport = self.transport_entity(boarding.transport);
            let near = transport.is_some_and(|transport| {
                let there = self.ecs.get::<&Position>(transport).expect("units have positions").0.xy();
                let transport_radius = self.ecs.get::<&UnitStats>(transport).expect("units have stats").radius;
                let within = reach(radius, transport_radius, BOARDING_REACH_UNITS);
                here.distance_squared(&there) <= wide_mul(within, within)
            });
            let size = self.ecs.get::<&super::components::Blueprinted>(entity).ok().and_then(|unit| transport_size(self.blueprints.get(unit.0)));
            let room = match (transport, size) {
                (Some(transport), Some(size)) => {
                    let def = self.ecs.get::<&super::components::Blueprinted>(transport).ok().and_then(|unit| self.blueprints.get(unit.0).transport);
                    def.is_some_and(|def| fits(def, self.cargo_counts(transport), size))
                }
                _ => false,
            };
            let still_going = transport.is_some() && order.kind != OrderKind::Idle && order.route == boarding.route;
            if near && room {
                self.boarding.remove(index);
                let _ = self.ecs.remove_one::<Boarding>(entity);
                self.stow(id, entity, boarding.transport);
            } else if !still_going || (near && !room) {
                // Called off, out of room, or the transport is gone.
                self.boarding.remove(index);
                let _ = self.ecs.remove_one::<Boarding>(entity);
                if near && !room {
                    self.set_order(id, Order::IDLE);
                }
            }
        }

        if self.current_tick.is_multiple_of(FETCH_TICKS) {
            self.fetch_boarders();
        }

        // Unloading, and carrying.
        for index in 0..self.transports.len() {
            let (_, entity) = self.transports[index];
            let Some((point, route)) = self.ecs.get::<&Transport>(entity).expect("transport list only holds transports").unload else {
                self.carry_along(entity);
                continue;
            };
            let order = *self.ecs.get::<&Order>(entity).expect("units have orders");
            if order.kind != OrderKind::Idle && order.route != route {
                // Sent somewhere else instead.
                self.ecs.get::<&mut Transport>(entity).expect("transport list only holds transports").unload = None;
                self.carry_along(entity);
                continue;
            }
            let here = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
            let within = fp_int(UNLOAD_REACH_UNITS);
            if here.distance_squared(&point) > wide_mul(within, within) {
                self.carry_along(entity);
                continue;
            }
            let cargo = {
                let mut transport = self.ecs.get::<&mut Transport>(entity).expect("transport list only holds transports");
                transport.unload = None;
                std::mem::take(&mut transport.cargo)
            };
            // Red searches the other way round, so mirror-image drops stay mirror images.
            let mirror = self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == super::components::Team::Red);
            let mut taken: Vec<(usize, usize)> = Vec::new();
            for carried in cargo {
                self.unstow(carried, point, mirror, &mut taken);
            }
        }
    }

    /// Sends each transport that waits, with nothing else to do, to the nearest unit that is to
    /// board it and can come no nearer. The middle of a group spread round a lagoon is
    /// over the water, where none of them could get to it (2026-12-31).
    fn fetch_boarders(&mut self) {
        let mut trips: BTreeMap<SimId, (i64, SimId, Vec2Fp)> = BTreeMap::new();
        for &(id, entity) in &self.boarding {
            let transport = self.ecs.get::<&Boarding>(entity).expect("boarding list only holds boarders").transport;
            let Some(carrier) = self.transport_entity(transport) else { continue };
            let waits = self.ecs.get::<&Order>(carrier).is_ok_and(|order| order.kind == OrderKind::Idle)
                && self.ecs.get::<&Transport>(carrier).is_ok_and(|transport| transport.gathering && transport.unload.is_none())
                && self.ecs.get::<&super::components::Flight>(carrier).is_ok_and(|flight| flight.refit.is_none());
            let here = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
            // As near as its way brings it, or with no way at all.
            let stopped = self.ecs.get::<&Velocity>(entity).is_ok_and(|velocity| velocity.0.xy().length_squared() < FpWide::ONE) || {
                let (route, reach) = (self.ecs.get::<&Order>(entity).expect("units have orders").route, self.ecs.get::<&UnitStats>(entity).expect("units have stats").radius * 6);
                self.flow_field.goal_cell(route).is_some_and(|(x, y)| {
                    let middle = |cell: usize| fp_int(cell as i32 * TERRAIN_CELL_UNITS + TERRAIN_CELL_UNITS / 2);
                    here.distance_squared(&Vec2Fp::new(middle(x), middle(y))) <= wide_mul(reach, reach)
                })
            };
            if !waits || !stopped {
                continue;
            }
            let there = self.ecs.get::<&Position>(carrier).expect("units have positions").0.xy();
            let trip = (here.distance_squared(&there).to_bits(), id, here);
            trips.entry(transport).and_modify(|best| {
                if (trip.0, trip.1) < (best.0, best.1) {
                    *best = trip;
                }
            }).or_insert(trip);
        }
        for (transport, (_, _, goal)) in trips {
            self.assign_route(&[transport], OrderKind::Move, goal, None);
        }
    }

    /// Whether a unit with no way to the transport it is to board will have it come for it
    /// (`fetch_boarders`), rather than sent somewhere else.
    pub(super) fn awaits_transport(&self, entity: hecs::Entity) -> bool {
        let Ok(boarding) = self.ecs.get::<&Boarding>(entity) else { return false };
        let Some(carrier) = self.transport_entity(boarding.transport) else { return false };
        self.ecs.get::<&Transport>(carrier).is_ok_and(|transport| transport.gathering)
    }

    /// Keeps what a transport carries at its position, so that it is set down, or left as
    /// wreckage, where the transport is.
    fn carry_along(&mut self, transport: hecs::Entity) {
        let Ok(cargo) = self.ecs.get::<&Transport>(transport).map(|transport| transport.cargo.clone()) else {
            return;
        };
        if cargo.is_empty() {
            return;
        }
        let at = self.ecs.get::<&Position>(transport).expect("units have positions").0;
        for id in cargo {
            if let Ok(index) = self.carried.binary_search_by_key(&id, |unit| unit.0) {
                let entity = self.carried[index].1;
                self.ecs.get::<&mut Position>(entity).expect("units have positions").0 = at;
            }
        }
    }

    /// Takes a unit off the map and into a transport.
    fn stow(&mut self, id: SimId, entity: hecs::Entity, transport: SimId) {
        self.set_order(id, Order::IDLE);
        self.release_unit_plans(entity);
        if let Ok(mut builder) = self.ecs.get::<&mut Builder>(entity) {
            builder.tasks.clear();
        }
        // Orders queued while it walked to the transport go with the queue itself (their routes
        // were handed back above): an empty queue left behind came back off the transport in
        // the list of queues, and the next tick took the first of no orders and panicked (the
        // order fuzzer's seed 6 on the skirmish map, 2026-12-09: Load, then a queued move).
        if self.ecs.remove_one::<OrderQueue>(entity).is_ok() {
            self.order_queues.retain(|queue| queue.0 != id);
        }
        // A patrol ends on board, and leaves the patrol list with its component: kept listed, it
        // came back off the transport in the list without one, and the next idle tick panicked
        // (the order fuzzer, nightly 2026-12-19: scattered_isles seed 2080613, saddleback 2080513).
        self.end_patrol(id, entity);
        let _ = self.ecs.remove_one::<LeavingFactory>(entity);
        self.ecs.get::<&mut Velocity>(entity).expect("units have velocities").0 = Vec3Fp::ZERO;
        let mut lists = 0_u32;
        for (bit, list) in self.carried_unit_lists().into_iter().enumerate() {
            if let Ok(at) = list.binary_search_by_key(&id, |unit| unit.0) {
                list.remove(at);
                lists |= 1 << bit;
            }
        }
        if let Ok(at) = self.units.binary_search_by_key(&id, |unit| unit.0) {
            self.units.remove(at);
        }
        self.ecs.insert_one(entity, Carried { transport, lists }).expect("unit is live");
        let at = self.carried.binary_search_by_key(&id, |unit| unit.0).unwrap_err();
        self.carried.insert(at, (id, entity));
        if let Some(transport) = self.transport_entity(transport) {
            self.ecs.get::<&mut Transport>(transport).expect("transport list only holds transports").cargo.push(id);
        }
    }

    /// Puts a carried unit back on the map, on the nearest cell to `point` that it can stand on
    /// and that nothing set down with it has taken. Cells equally near are tried in a fixed order,
    /// turned about the center for `mirror`, Red's, so that both sides break the ties alike.
    fn unstow(&mut self, id: SimId, point: Vec2Fp, mirror: bool, taken: &mut Vec<(usize, usize)>) {
        let Ok(index) = self.carried.binary_search_by_key(&id, |unit| unit.0) else {
            return;
        };
        let entity = self.carried[index].1;
        let class = self.ecs.get::<&UnitStats>(entity).expect("units have stats").move_class;
        let radius = self.ecs.get::<&UnitStats>(entity).expect("units have stats").radius;
        let (center_x, center_y) = self.terrain.cell_of(point);
        let cells = self.terrain.cells_per_side() as i32;
        let cell_size = fp_int(TERRAIN_CELL_UNITS);
        let mut spot = None;
        'rings: for ring in 0..=UNLOAD_SPREAD_CELLS {
            for dy in -ring..=ring {
                for dx in -ring..=ring {
                    if dx.abs() != ring && dy.abs() != ring {
                        continue;
                    }
                    let turn = if mirror { -1 } else { 1 };
                    let (x, y) = (center_x as i32 + dx * turn, center_y as i32 + dy * turn);
                    if !(0..cells).contains(&x) || !(0..cells).contains(&y) || taken.contains(&(x as usize, y as usize)) {
                        continue;
                    }
                    let at = Vec2Fp::new(cell_size * x + cell_size / 2, cell_size * y + cell_size / 2);
                    if self.terrain.passable_for(class, at) {
                        spot = Some((x as usize, y as usize, at));
                        break 'rings;
                    }
                }
            }
        }
        let Some((x, y, at)) = spot else {
            // Nowhere to stand within reach: it stays on board.
            if let Some(transport) = self.ecs.get::<&Carried>(entity).ok().map(|carried| carried.transport).and_then(|transport| self.transport_entity(transport)) {
                self.ecs.get::<&mut Transport>(transport).expect("transport list only holds transports").cargo.push(id);
            }
            return;
        };
        taken.push((x, y));
        let ground = match class {
            MoveClass::Hover => self.terrain.height_at(at).max(self.terrain.water_level()),
            _ => self.terrain.height_at(at),
        };
        self.ecs.get::<&mut Position>(entity).expect("units have positions").0 = Vec3Fp::new(at.x, at.y, ground + radius);
        let carried = self.ecs.remove_one::<Carried>(entity).expect("carried list only holds carried units");
        self.carried.remove(index);
        let at = self.units.binary_search_by_key(&id, |unit| unit.0).unwrap_err();
        self.units.insert(at, (id, entity));
        for (bit, list) in self.carried_unit_lists().into_iter().enumerate() {
            if carried.lists & (1 << bit) != 0 {
                if let Err(at) = list.binary_search_by_key(&id, |unit| unit.0) {
                    list.insert(at, (id, entity));
                }
            }
        }
    }

    /// Destroys a unit inside a transport that has gone down, leaving its wreckage there.
    pub(super) fn destroy_carried(&mut self, id: SimId) {
        let Ok(index) = self.carried.binary_search_by_key(&id, |unit| unit.0) else {
            return;
        };
        let (_, entity) = self.carried.remove(index);
        self.remove_carried_unit(entity);
    }
}
