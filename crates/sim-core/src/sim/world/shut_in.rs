//! Units shut in by their own side's structures, and how they get out (`sim::pockets`).

use super::*;
use crate::sim::flowfield::clearance_for_radius;
use crate::sim::pockets::{line_is_crossable, nearest_outside, pocket};

fn cell_middle((x, y): (usize, usize)) -> Vec2Fp {
    let middle = |cell: usize| fp_int(cell as i32 * TERRAIN_CELL_UNITS + TERRAIN_CELL_UNITS / 2);
    Vec2Fp::new(middle(x), middle(y))
}

impl SimWorld {
    /// Whether a point is in a pocket of ground closed off all round, or on closed ground, unless
    /// `with` is in the same pocket.
    pub(in crate::sim) fn is_shut_in(&self, class: MoveClass, point: Vec2Fp, with: Option<Vec2Fp>) -> bool {
        let cells = self.terrain.cells_per_side();
        let Some(cost) = self.terrain.cost_grid(class) else { return false };
        pocket(cost, cells, self.terrain.unit_cell_of(point)).is_some_and(|pocket| {
            with.is_none_or(|with| {
                let (x, y) = self.terrain.unit_cell_of(with);
                pocket.binary_search(&(y * cells + x)).is_err()
            })
        })
    }

    /// The nearest open ground to `from`, outside every pocket, that is a straight drive away
    /// over nothing but open ground and the team's own structures: not over a cliff, nor through
    /// an enemy's walls.
    pub(in crate::sim) fn way_out(&mut self, class: MoveClass, clearance: u8, team: Team, from: Vec2Fp, toward: Vec2Fp) -> Option<Vec2Fp> {
        let grid = self.flow_field.open_grid(class, clearance, &self.terrain);
        let cost = self.terrain.cost_grid(class)?;
        let cells = self.terrain.cells_per_side();
        let crossable = |x: usize, y: usize| cost[y * cells + x] != crate::sim::terrain::COST_IMPASSABLE || self.stands_on(team, x as u32, y as u32);
        nearest_outside(&grid, &self.terrain, from, toward, None, |cell| line_is_crossable(&self.terrain, from, cell_middle(cell), clearance, crossable)).map(cell_middle)
    }

    /// The nearest open ground to a factory's exit that nothing is built on, if the exit is on an
    /// apron, its own factory's or the next one's.
    pub(in crate::sim) fn clear_of_aprons(&self, class: MoveClass, exit: Vec2Fp, toward: Vec2Fp) -> Option<Vec2Fp> {
        let built_on = |(x, y): (usize, usize)| self.is_built_on(x as u32, y as u32);
        let home = self.terrain.unit_cell_of(exit);
        if !built_on(home) {
            return None;
        }
        let cost = self.terrain.cost_grid(class)?;
        nearest_outside(cost, &self.terrain, exit, toward, Some(home), |cell| !built_on(cell)).map(cell_middle)
    }

    /// Where to send a unit at `start` that is told to go to `goal`: there, unless it is on a
    /// structure or other closed ground whose nearest open cell is in a pocket, or on a factory's
    /// apron. Then it is the nearest outside with nothing built on it, so that a rally point set
    /// on a factory's pad does not fill the gap or the lane beside it.
    pub(in crate::sim) fn goal_outside_pockets(&mut self, class: MoveClass, clearance: u8, start: Vec2Fp, goal: Vec2Fp) -> Vec2Fp {
        let (goal_x, goal_y) = self.terrain.unit_cell_of(goal);
        let on_apron = self.is_built_on(goal_x as u32, goal_y as u32);
        if class == MoveClass::Air || (self.terrain.passable_for(class, goal) && !on_apron) {
            return goal;
        }
        let grid = self.flow_field.open_grid(class, clearance, &self.terrain);
        let cells = self.terrain.cells_per_side();
        let home = self.terrain.unit_cell_of(start);
        let shut = |cell: (usize, usize)| pocket(&grid, cells, cell).is_some_and(|pocket| pocket.binary_search(&(home.1 * cells + home.0)).is_err());
        let nearest = self.flow_field.nearest_fit(class, clearance, &self.terrain, goal);
        let free = |(x, y): (usize, usize)| !self.is_built_on(x as u32, y as u32);
        match nearest {
            Some(nearest) if !free(self.terrain.unit_cell_of(nearest)) || shut(self.terrain.unit_cell_of(nearest)) => nearest_outside(&grid, &self.terrain, goal, start, Some(home), free).map_or(goal, cell_middle),
            _ => goal,
        }
    }

    /// Units whose routes have no way on. One shut in by its own side's structures drives straight
    /// out over them, as a new unit drives out of its factory, and then goes on with its order.
    /// The rest have their orders ended, and are returned.
    pub(super) fn free_shut_in(&mut self, units: Vec<(SimId, hecs::Entity)>) -> Vec<SimId> {
        let mut unreachable = Vec::new();
        for (id, entity) in units {
            let (class, radius, team) = {
                let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
                (stats.move_class, stats.radius, stats.team)
            };
            let here = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
            let order = *self.ecs.get::<&Order>(entity).expect("units have orders");
            let clearance = clearance_for_radius(radius);
            let shut_in = {
                let grid = self.flow_field.open_grid(class, clearance, &self.terrain);
                pocket(&grid, self.terrain.cells_per_side(), self.terrain.unit_cell_of(here)).is_some()
            };
            let toward = self.flow_field.goal(order.route).unwrap_or(here);
            if let Some(exit) = shut_in.then(|| self.way_out(class, clearance, team, here, toward)).flatten() {
                let leaving = LeavingFactory { exit, rally: None, ferry: None, route: Vec::new() };
                self.ecs.insert_one(entity, leaving).expect("the unit just moved");
                continue;
            }
            if self.ends_short_of_its_spot(id, entity) || self.awaits_transport(entity) {
                continue;
            }
            self.flow_field.release(order.route);
            *self.ecs.get::<&mut Order>(entity).expect("units have orders") = Order::IDLE;
            unreachable.push(id);
        }
        unreachable
    }
}
