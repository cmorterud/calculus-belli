//! Where its structures go: deposits, vents, and open ground by the base, on a plan that is the
//! same for both sides turned about the map.

use super::*;

const SEARCH_RINGS: i32 = 60;
/// How far from home the AI goes to build on a geothermal vent.
const VENT_REACH_UNITS: i32 = 2_500;
/// How long before trying a deposit again, in case a hidden enemy holds it.
const DEPOSIT_RETRY_TICKS: u32 = 1_500;

impl AiBrain {
    /// The corner cell for a geothermal plant over the free vent nearest home, if one is
    /// within reach of the base.
    pub(super) fn vent_site(&self, world: &SimWorld, planned: &[(u32, u32)]) -> Option<(u32, u32)> {
        let plant = self.roster().geothermal;
        let half = u32::from(world.blueprints.get(plant).footprint) / 2;
        let reach = wide_mul(fp_int(VENT_REACH_UNITS), fp_int(VENT_REACH_UNITS));
        world
            .vents
            .iter()
            .filter(|vent| vent.0 >= half && vent.1 >= half)
            .map(|&vent| (vent, (vent.0 - half, vent.1 - half)))
            .filter(|&(_, cell)| !planned.contains(&cell) && world.can_place(plant, cell.0, cell.1))
            // How far the vent itself is, the plant's middle, not its corner cell, which lies to
            // one side and made a side's choice between two vents nearly as near lean one way for
            // both sides; and ties go by the vent as Blue's side sees it, so that a mirrored map
            // gets mirrored choices.
            .map(|(vent, cell)| {
                let at = cell_center(vent);
                let seen = self.plan_position(world, at);
                (at.distance_squared(&self.home), seen.x, seen.y, cell)
            })
            .filter(|&(distance, ..)| distance <= reach)
            .min()
            .map(|(.., cell)| cell)
    }

    pub(super) fn nearest_deposit(&self, world: &SimWorld, forces: &Forces, position: Vec2Fp, is_commander: bool, planned: &[(u32, u32)]) -> Option<(u32, u32)> {
        let leash = fp_int(COMMANDER_LEASH_UNITS);
        let mut best: Option<(FpWide, (u32, u32))> = None;
        for &cell in &world.deposits {
            let center = cell_center(cell);
            // Stay on our side of the map, where an engineer has a chance of surviving.
            if center.distance_squared(&self.home) > center.distance_squared(&self.enemy_home) {
                continue;
            }
            if is_commander && center.distance_squared(&self.home) > wide_mul(leash, leash) {
                continue;
            }
            // Its allies' too: in team matches its engineers walked to every extractor an ally had
            // on their side of the map, found it taken, and tried them all again a few minutes on.
            if forces.extractors.contains(&cell) || planned.contains(&cell) || world.stands_on(self.team, cell.0, cell.1) {
                continue;
            }
            let recently_tried = self.deposit_attempts.iter().any(|&(tried, tick)| {
                tried == cell && world.current_tick.saturating_sub(tick) < DEPOSIT_RETRY_TICKS
            });
            if recently_tried {
                continue;
            }
            let distance = center.distance_squared(&position);
            if best.is_none_or(|(closest, _)| distance < closest) {
                best = Some((distance, cell));
            }
        }
        best.map(|(_, cell)| cell)
    }

    /// Generators go along a factory's east and west sides, for the discount. The
    /// north and south sides stay clear, because that is where units come out.
    /// Larger generators go wherever there is room near home.
    pub(super) fn generator_site(&self, world: &SimWorld, forces: &Forces, generator: BlueprintId, planned: &[(u32, u32)]) -> Option<(u32, u32)> {
        let size = footprint(world, generator);
        if size > 1 {
            return self.site_near_home(world, generator, 1, planned);
        }
        for factory in forces.factories.iter().filter(|factory| factory.finished) {
            let (x, y) = self.flip_site(world, cell_i32(factory.cell), footprint(world, factory.blueprint));
            for offset in 0..3 {
                for cell_x in [x - 1, x + 3] {
                    let Some(cell) = self.world_site(world, (cell_x, y + offset), size) else {
                        continue;
                    };
                    if world.can_place(generator, cell.0, cell.1) && !planned.contains(&cell) {
                        return Some(cell);
                    }
                }
            }
        }
        self.site_near_home(world, generator, 1, planned)
    }

    /// Storage goes on an extractor's edges, for its output bonus.
    pub(super) fn storage_site(&self, world: &SimWorld, forces: &Forces, planned: &[(u32, u32)]) -> Option<(u32, u32)> {
        let storage = self.roster().storage;
        let size = footprint(world, storage);
        for &extractor in &forces.extractors {
            let (x, y) = self.flip_site(world, cell_i32(extractor), 1);
            for site in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                let Some(cell) = self.world_site(world, site, size) else {
                    continue;
                };
                if world.can_place(storage, cell.0, cell.1) && !planned.contains(&cell) {
                    return Some(cell);
                }
            }
        }
        None
    }

    pub(super) fn site_near_home(&self, world: &SimWorld, blueprint: BlueprintId, gap: i32, planned: &[(u32, u32)]) -> Option<(u32, u32)> {
        let home = self.plan_position(world, self.home);
        self.search_site(world, blueprint, gap, cell_i32(cell_of(home)), planned)
    }

    /// On the plan, the enemy is always up and to the right.
    pub(super) fn site_towards_enemy(&self, world: &SimWorld, blueprint: BlueprintId, planned: &[(u32, u32)]) -> Option<(u32, u32)> {
        let home = self.plan_position(world, self.home);
        let spot = Vec2Fp::new(home.x + fp_int(400), home.y + fp_int(400));
        self.search_site(world, blueprint, 1, cell_i32(cell_of(spot)), planned)
    }

    /// Scans square rings around a cell of the plan for a spot with a clear gap around it,
    /// so that the base never walls itself in.
    fn search_site(&self, world: &SimWorld, blueprint: BlueprintId, gap: i32, center: (i32, i32), planned: &[(u32, u32)]) -> Option<(u32, u32)> {
        let size = footprint(world, blueprint);
        for ring in 4..SEARCH_RINGS {
            for dy in -ring..=ring {
                for dx in -ring..=ring {
                    if dx.abs() != ring && dy.abs() != ring {
                        continue;
                    }
                    let Some(cell) = self.world_site(world, (center.0 + dx, center.1 + dy), size) else {
                        continue;
                    };
                    let (x, y) = cell_i32(cell);
                    if x < gap || y < gap {
                        continue;
                    }
                    let clear = (y - gap..y + size + gap).all(|row| {
                        (x - gap..x + size + gap).all(|column| {
                            let spot = (column as u32, row as u32);
                            world.terrain.cell_is_open(spot.0, spot.1) && !world.is_built_on(spot.0, spot.1) && !planned.contains(&spot)
                        })
                    });
                    if clear && world.can_place(blueprint, cell.0, cell.1) {
                        return Some(cell);
                    }
                }
            }
        }
        None
    }

    /// The AI lays out its base on a plan drawn from Blue's side of the map. Red's plan is
    /// Blue's turned 180 degrees about the map's center, with each footprint turned too, so
    /// that on a mirrored map both teams get the same layout. Turning is its own inverse.
    pub(super) fn flip_site(&self, world: &SimWorld, cell: (i32, i32), size: i32) -> (i32, i32) {
        if self.side > 0 {
            return cell;
        }
        let last = world.terrain.map_units() / TERRAIN_CELL_UNITS - 1;
        (last - cell.0 - size + 1, last - cell.1 - size + 1)
    }

    /// Where a site of the plan lands on the map, if it is on the map at all.
    pub(super) fn world_site(&self, world: &SimWorld, cell: (i32, i32), size: i32) -> Option<(u32, u32)> {
        let (x, y) = self.flip_site(world, cell, size);
        (x >= 0 && y >= 0).then_some((x as u32, y as u32))
    }

    /// A map position, as seen on the plan.
    pub(super) fn plan_position(&self, world: &SimWorld, position: Vec2Fp) -> Vec2Fp {
        if self.side > 0 {
            return position;
        }
        let map = fp_int(world.terrain.map_units());
        Vec2Fp::new(map - position.x, map - position.y)
    }

    /// The nearest site that is still free, with a cell of open water around it so that
    /// factories do not wall each other in.
    pub(super) fn naval_site(&self, world: &SimWorld, factory: BlueprintId, planned: &[(u32, u32)]) -> Option<(u32, u32)> {
        let size = footprint(world, factory) as u32;
        let plan = self.naval_plan.as_ref()?;
        plan.sites.iter().copied().find(|&(x, y)| {
            let clear = (y.saturating_sub(1)..y + size + 1).all(|row| (x.saturating_sub(1)..x + size + 1).all(|column| world.terrain.cell_is_navigable(column, row) && !planned.contains(&(column, row))));
            clear && world.can_place(factory, x, y)
        })
    }
}

pub(super) fn footprint(world: &SimWorld, blueprint: BlueprintId) -> i32 {
    i32::from(world.blueprints.get(blueprint).footprint)
}

/// Every cell a structure with its corner at `corner` covers. Planned sites are kept as their
/// whole footprints: a corner alone is the bottom-left on Blue's plan but the top-right on Red's,
/// turned about the map, so the two sides would keep different ground clear around it.
pub(super) fn footprint_cells(world: &SimWorld, blueprint: BlueprintId, corner: (u32, u32)) -> impl Iterator<Item = (u32, u32)> {
    let size = world.blueprints.get(blueprint).footprint.max(1) as u32;
    (0..size * size).map(move |index| (corner.0 + index % size, corner.1 + index / size))
}

pub(super) const fn cell_i32(cell: (u32, u32)) -> (i32, i32) {
    (cell.0 as i32, cell.1 as i32)
}
