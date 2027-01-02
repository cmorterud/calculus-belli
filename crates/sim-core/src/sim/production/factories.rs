//! What leaves a factory: which way it faces in the bay, the way out, and where it goes from there.

use super::*;

/// A factory's exits, best first: its two open ends, east and west, the one facing `toward`
/// first, then its closed sides, for when both ends are blocked. When two face it equally,
/// the one clockwise of it wins. Both measures turn with the map, so a factory on a mirrored
/// map picks the mirrored exit.
fn exit_order(center: Vec2Fp, toward: Vec2Fp) -> [(i32, i32); 4] {
    let (dx, dy) = (toward.x - center.x, toward.y - center.y);
    let mut exits = [(0, -1), (1, 0), (0, 1), (-1, 0)];
    // With unit sides, the dot and cross products need no multiplication.
    let pick = |x: i32, y: i32, along_x: Fp, along_y: Fp| match (x, y) {
        (1, _) => along_x,
        (-1, _) => -along_x,
        (_, 1) => along_y,
        _ => -along_y,
    };
    exits.sort_by_key(|&(x, y)| (x == 0, std::cmp::Reverse(pick(x, y, dx, dy)), std::cmp::Reverse(pick(x, y, dy, -dx))));
    exits
}

/// Which way a unit stands in its factory's bay while it is built, and drives or flies out:
/// along the bay, the way that leaves it least to turn to face `toward`. A land factory's bay
/// is open east and west, a dock's slip north and south, and an air factory's pad all round.
/// Ties go to the way to the right of `toward`, so that a side turned half about the map
/// picks the turned way.
fn bay_heading(on_water: bool, flies: bool, center: Vec2Fp, toward: Vec2Fp) -> (i32, i32) {
    let (dx, dy) = (toward.x - center.x, toward.y - center.y);
    let ways: &[(i32, i32)] = if flies {
        &[(1, 0), (0, 1), (-1, 0), (0, -1)]
    } else if on_water {
        &[(0, 1), (0, -1)]
    } else {
        &[(1, 0), (-1, 0)]
    };
    // With unit sides, the dot and cross products need no multiplication.
    let along = |(x, y): (i32, i32), ax: Fp, ay: Fp| ax * x + ay * y;
    *ways
        .iter()
        .max_by_key(|&&way| (along(way, dx, dy), along(way, dy, -dx)))
        .expect("every bay has a way out")
}

/// The ways out of a bay after `heading`, best first: the other ways along the bay, then the
/// sides, for when the way ahead is blocked.
fn exits_after(heading: (i32, i32), center: Vec2Fp, toward: Vec2Fp) -> Vec<(i32, i32)> {
    let mut exits = vec![heading];
    exits.extend(exit_order(center, toward).into_iter().filter(|&way| way != heading));
    exits
}

impl SimWorld {
    /// Where a factory's units go: its rally point, or else the middle of the map.
    fn bay_target(&self, rally: Option<Vec2Fp>) -> Vec2Fp {
        rally.unwrap_or_else(|| {
            let middle = fp_int(self.terrain.map_units() / 2);
            Vec2Fp::new(middle, middle)
        })
    }

    /// Which way what `factory` is building stands in its bay (`bay_heading`).
    pub(in crate::sim) fn bay_heading_of(&self, factory: hecs::Entity, item: BlueprintId, center: Vec2Fp, rally: Option<Vec2Fp>) -> (i32, i32) {
        let on_water = self.ecs.get::<&Blueprinted>(factory).is_ok_and(|blueprint| self.blueprints.get(blueprint.0).on_water);
        let flies = self.blueprints.get(item).move_class() == super::super::components::MoveClass::Air;
        bay_heading(on_water, flies, center, self.bay_target(rally))
    }

    /// The factory whose rally point `factory` sends what it makes to: while it helps another,
    /// the one at the head of the line it is in (`helped_factories`), so that all that line makes
    /// gathers in one place; else itself. Where that one has no rally point, the next back along
    /// the line that has, which may be `factory`. Factories that help each other in a ring have
    /// no head: each keeps its own, or takes the next round the ring, and a helper from outside
    /// goes by the one it reaches the ring at.
    pub(in crate::sim) fn rally_source(&self, factory: hecs::Entity) -> hecs::Entity {
        let mut line = vec![factory];
        line.extend(self.helped_factories(factory));
        let last = line.len() - 1;
        let after_last = self.ecs.get::<&Factory>(line[last]).ok().and_then(|factory| factory.assisting).and_then(|helped| self.factory_entity(helped));
        let head = line.iter().position(|&entity| Some(entity) == after_last).unwrap_or(last);
        let has_rally = |entity: &hecs::Entity| self.ecs.get::<&Factory>(*entity).is_ok_and(|factory| factory.rally.is_some());
        line[head..].iter().chain(line[..head].iter().rev()).copied().find(has_rally).unwrap_or(factory)
    }

    /// Where a factory sends what it makes (`rally_source`).
    pub(in crate::sim) fn rally_of(&self, factory: hecs::Entity) -> Option<Vec2Fp> {
        self.ecs.get::<&Factory>(self.rally_source(factory)).ok().and_then(|factory| factory.rally)
    }

    pub(super) fn finish_factory_item(&mut self, entity: hecs::Entity, finished: BlueprintId, rally: Option<Vec2Fp>, route: Vec<super::super::components::RallyStop>, ferry: Option<SimId>) {
        let unit = self.blueprints.get(finished);
        if unit.is_factory_upgrade() {
            // An upgrade: the same structure takes on its new stats, at the same share of health.
            let (power, max_health, vision) = (unit.build_power, unit.health, unit.vision);
            self.ecs.get::<&mut Blueprinted>(entity).expect("factories have blueprints").0 = finished;
            self.ecs.get::<&mut Factory>(entity).expect("work item checked the factory").power = power;
            self.ecs.get::<&mut UnitStats>(entity).expect("units have stats").vision = vision;
            let mut health = self.ecs.get::<&mut Health>(entity).expect("units have health");
            let share = i64::from(health.current.to_bits()) * i64::from(max_health.to_bits()) / i64::from(health.max.to_bits());
            health.current = Fp::from_bits(share as i32);
            health.max = max_health;
            drop(health);
            self.note_discount(entity, self.mass_discount(entity));
            return;
        }
        let center = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
        let factory_radius = self.ecs.get::<&UnitStats>(entity).expect("units have stats").radius;
        let reach = factory_radius + unit.radius + fp_int(6);
        let toward = self.bay_target(rally);
        let heading = self.bay_heading_of(entity, finished, center, rally);
        // Out the way it faces, unless that is blocked, or leads into a gap that structures have
        // closed off, which it could not leave.
        let (class, team) = (unit.move_class(), self.ecs.get::<&UnitStats>(entity).expect("units have stats").team);
        let at = |(x, y): (i32, i32), reach: Fp| ((x, y), center + Vec2Fp::new(reach * x, reach * y));
        let apron = self.blueprints.get(self.ecs.get::<&Blueprinted>(entity).expect("factories have blueprints").0).apron_cells();
        let mut exits: Vec<_> = if apron > 0 {
            // Only by its doors, never through a side: past its apron, or, where something stands
            // there, onto it, and from there along the lane.
            let footprint = *self.ecs.get::<&Footprint>(entity).expect("structures have footprints");
            let on_apron = fp_int((footprint.size - apron) as i32 * TERRAIN_CELL_UNITS / 2);
            [heading, (-heading.0, -heading.1)].into_iter().flat_map(|way| [at(way, reach), at(way, on_apron)]).collect()
        } else {
            exits_after(heading, center, toward).into_iter().map(|way| at(way, reach)).collect()
        };
        exits.retain(|(_, point)| self.terrain.in_bounds(*point) && self.terrain.passable_for(class, *point));
        let flies = class == super::super::components::MoveClass::Air;
        // A rally point on a factory's apron is on the factory: nobody is meant to stay there.
        let meant = rally.filter(|&rally| {
            let (x, y) = self.terrain.unit_cell_of(rally);
            !self.is_built_on(x as u32, y as u32)
        });
        let exit = exits
            .iter()
            .find(|(_, point)| flies || !self.is_shut_in(class, *point, meant))
            .map(|&(way, point)| (Some(way), point))
            .or_else(|| self.way_out(class, 0, team, center, toward).map(|point| (None, point)))
            .or_else(|| exits.first().map(|&(way, point)| (Some(way), point)))
            .or_else(|| {
                super::super::flowfield::nearest_passable_cell_for(&self.terrain, class, center).map(|(x, y)| (None, cell_center(x as u32, y as u32, 1)))
            });
        let Some((way, exit)) = exit else {
            return;
        };
        // It is built in the bay, so it starts there. An aircraft lifts off and flies; anything
        // else drives out of the open end first (`LeavingFactory`), then heads for the rally.
        let id = self.spawn_mobile_inner(finished, self.owner_of(entity), center, true);
        self.tally_built(self.find_unit(id).expect("just spawned").1);
        self.note_discount(self.find_unit(id).expect("just spawned").1, self.mass_discount(entity));
        // It faces the way it stood in the bay, which is the way it leaves.
        let (x, y) = way.unwrap_or(heading);
        if let Ok(mut turning) = self.ecs.get::<&mut Turning>(self.find_unit(id).expect("just spawned").1) {
            turning.facing = Vec2Fp::new(fp_int(x), fp_int(y));
        }
        if flies {
            if route.is_empty() {
                // With no rally point, it clears the pad for the next.
                self.assign_route(&[id], OrderKind::Move, rally.unwrap_or(exit), None);
            } else {
                self.send_along_rally(id, exit, &route);
            }
        } else {
            // With no rally point it would stop in the lane, in the way of the next: it goes on to
            // the nearest ground with nothing built on it.
            let rally = rally.or_else(|| if apron > 0 { self.clear_of_aprons(class, exit, toward) } else { None });
            let entity = self.find_unit(id).expect("just spawned").1;
            self.ecs.insert_one(entity, super::super::components::LeavingFactory { exit, rally, ferry, route }).expect("just spawned");
        }
    }
}
