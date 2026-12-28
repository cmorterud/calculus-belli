//! Whether the world's own books agree (2026-12-27): every list of units against the components
//! it is for, every route against the orders that hold it, every structure against the cells it
//! stands on, and everything aboard a transport against the transport. A unit left in a list
//! after it lost what the list is for has crashed matches minutes later (a transport's cargo in
//! `order_queues`, then in `patrols`), and a route nobody hands back is steered and hashed for
//! the rest of the match. Read only: `invariants` asks after a tick, and nothing in a match does.

use std::collections::BTreeMap;

use super::components::*;
use super::world::SimWorld;

/// What is wrong, and with which unit.
pub type Fault = (Option<SimId>, String);

impl SimWorld {
    /// Every way the world's lists, routes, cells and cargo disagree with its units, between ticks.
    pub fn faults(&self) -> Vec<Fault> {
        let mut found = Vec::new();
        self.list_faults(&mut found);
        self.route_faults(&mut found);
        self.ground_faults(&mut found);
        self.cargo_faults(&mut found);
        found
    }

    /// Each list is sorted by id with no repeats, holds every unit with its component, and no other.
    fn list_faults(&self, found: &mut Vec<Fault>) {
        type List<'a> = (&'a str, &'a [(SimId, hecs::Entity)], &'a dyn Fn(hecs::EntityRef<'_>) -> bool);
        let moves = |entity: hecs::EntityRef<'_>, class: MoveClass| entity.get::<&UnitStats>().is_some_and(|stats| stats.move_class == class && !stats.is_structure);
        let lists: [List; 24] = [
            ("builders", &self.builders, &|entity| entity.has::<Builder>()),
            ("factories", &self.factories, &|entity| entity.has::<Factory>()),
            ("silos", &self.silos, &|entity| entity.has::<MissileQueue>()),
            ("structures", &self.structures, &|entity| entity.get::<&UnitStats>().is_some_and(|stats| stats.is_structure)),
            ("patrols", &self.patrols, &|entity| entity.has::<Patrol>()),
            ("order queues", &self.order_queues, &|entity| entity.has::<OrderQueue>()),
            ("veterans", &self.veterans, &|entity| entity.get::<&Veterancy>().is_some_and(|veterancy| veterancy.rank > 0)),
            ("shields", &self.shields, &|entity| entity.has::<Shield>()),
            ("missile defenses", &self.missile_defenses, &|entity| entity.has::<MissileDefense>()),
            ("upgrading", &self.upgrading, &|entity| entity.has::<Upgrading>()),
            ("intel", &self.intel, &|entity| entity.has::<Intel>()),
            ("enhanced", &self.enhanced, &|entity| entity.has::<Enhancements>()),
            ("enhancing", &self.enhancing, &|entity| entity.has::<Enhancing>()),
            ("teleporting", &self.teleporting, &|entity| entity.has::<Teleporting>()),
            ("self-destructing", &self.self_destructing, &|entity| entity.has::<SelfDestructing>()),
            ("being captured", &self.being_captured, &|entity| entity.has::<BeingCaptured>()),
            ("aircraft", &self.aircraft, &|entity| entity.has::<Flight>()),
            ("torpedo defenses", &self.torpedo_defenses, &|entity| entity.has::<TorpedoDefense>()),
            ("submarines", &self.submarines, &|entity| moves(entity, MoveClass::Submarine)),
            ("seabed walkers", &self.seabed_walkers, &|entity| moves(entity, MoveClass::Seabed)),
            ("transports", &self.transports, &|entity| entity.has::<Transport>()),
            ("boarding", &self.boarding, &|entity| entity.has::<Boarding>()),
            ("disabled", &self.disabled, &|entity| entity.has::<Stunned>() || entity.has::<Held>() || (entity.has::<Construction>() && entity.get::<&UnitStats>().is_some_and(|stats| !stats.is_structure))),
            ("tractors", &self.tractors, &|entity| entity.has::<TractorBeam>()),
        ];
        for (name, list, belongs) in lists {
            if let Some(pair) = list.windows(2).find(|pair| pair[0].0 >= pair[1].0) {
                found.push((Some(pair[1].0), format!("out of order, or twice, in the {name} list")));
            }
            for &(id, entity) in list {
                if self.unit_entity(id) != Some(entity) {
                    found.push((Some(id), format!("in the {name} list but not a unit on the map")));
                } else if !self.ecs.entity(entity).is_ok_and(belongs) {
                    found.push((Some(id), format!("in the {name} list without what it is for")));
                }
            }
            for &(id, entity) in &self.units {
                if list.binary_search_by_key(&id, |unit| unit.0).is_err() && self.ecs.entity(entity).is_ok_and(belongs) {
                    found.push((Some(id), format!("missing from the {name} list")));
                }
            }
        }
        for &id in &self.surfaced {
            if self.submarines.binary_search_by_key(&id, |unit| unit.0).is_err() {
                found.push((Some(id), "surfaced, but no submarine".to_string()));
            }
        }
    }

    /// Each route is held once for every order on it: under way, waiting in a queue, or among a
    /// builder's tasks and not yet started.
    fn route_faults(&self, found: &mut Vec<Fault>) {
        let mut held: BTreeMap<u32, (u32, SimId)> = BTreeMap::new();
        let mut hold = |id: SimId, order: &Order| held.entry(order.route).or_insert((0, id)).0 += 1;
        for &(id, entity) in self.units.iter().chain(&self.carried) {
            if let Ok(order) = self.ecs.get::<&Order>(entity) {
                if order.kind != OrderKind::Idle {
                    hold(id, &order);
                }
            }
            if let Ok(queue) = self.ecs.get::<&OrderQueue>(entity) {
                queue.0.iter().for_each(|order| hold(id, order));
            }
            if let Ok(builder) = self.ecs.get::<&Builder>(entity) {
                for task in &builder.tasks {
                    if let BuildTask::Walk { order, started: false } = task {
                        hold(id, order);
                    }
                }
            }
        }
        let routes = self.flow_field.references();
        for (route, references) in &routes {
            let (holders, id) = held.get(route).map_or((0, None), |&(count, id)| (count, Some(id)));
            if holders != *references {
                found.push((id, format!("route {route} counts {references} references, and {holders} orders are on it")));
            }
        }
        for (route, &(_, id)) in &held {
            if !routes.contains_key(route) {
                found.push((Some(id), format!("on route {route}, which is gone")));
            }
        }
    }

    /// A structure stands on the cells of its footprint, and no cell is taken by anything else.
    fn ground_faults(&self, found: &mut Vec<Fault>) {
        let cells = self.terrain.cells_per_side() as u32;
        let mut stood_on: BTreeMap<u32, SimId> = BTreeMap::new();
        for &(id, entity) in &self.units {
            let Ok(footprint) = self.ecs.get::<&Footprint>(entity).map(|footprint| *footprint) else { continue };
            for y in footprint.cell_y..footprint.cell_y + footprint.size {
                for x in footprint.cell_x..footprint.cell_x + footprint.size {
                    if let Some(other) = stood_on.insert(y * cells + x, id) {
                        found.push((Some(id), format!("stands on cell {x} {y}, and so does unit {}", other.0)));
                    }
                }
            }
        }
        for (cell, id) in &self.occupancy {
            if stood_on.get(cell) != Some(id) {
                found.push((Some(*id), format!("holds cell {} {}, where it does not stand", cell % cells, cell / cells)));
            }
        }
        for (cell, id) in &stood_on {
            if !self.occupancy.contains_key(cell) {
                found.push((Some(*id), format!("stands on cell {} {}, which is marked free", cell % cells, cell / cells)));
            }
        }
    }

    /// Whatever is carried is aboard one transport, which has it among its cargo.
    fn cargo_faults(&self, found: &mut Vec<Fault>) {
        let mut aboard: Vec<SimId> = Vec::new();
        for &(id, entity) in &self.transports {
            if let Ok(transport) = self.ecs.get::<&Transport>(entity) {
                for &cargo in &transport.cargo {
                    if self.carried.binary_search_by_key(&cargo, |unit| unit.0).is_err() {
                        found.push((Some(id), format!("carries unit {}, which is not carried", cargo.0)));
                    }
                    aboard.push(cargo);
                }
            }
        }
        aboard.sort_unstable();
        if let Some(pair) = aboard.windows(2).find(|pair| pair[0] == pair[1]) {
            found.push((Some(pair[0]), "aboard twice".to_string()));
        }
        for &(id, _) in &self.carried {
            if aboard.binary_search(&id).is_err() {
                found.push((Some(id), "carried, but aboard no transport".to_string()));
            }
            if self.unit_entity(id).is_some() {
                found.push((Some(id), "carried, and on the map too".to_string()));
            }
        }
    }
}
