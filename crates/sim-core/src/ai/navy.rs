//! Its fleet: whether the map has a sea worth fighting over, what ships can reach from it, and
//! where they go.

use super::*;

/// How far from home it looks for water deep enough for a naval factory.
const NAVAL_REACH_UNITS: i32 = 7_000;
/// The least reach the fleet's guard is counted as having, for raiders near home (2026-11-25).
const GUARD_REACH_UNITS: i32 = 600;
/// How often ships out on the attack all take a fresh coastal target, and how often the idle among
/// them do (2026-11-25).
const FLEET_RETARGET_TICKS: u32 = 300;
const FLEET_IDLE_TICKS: u32 = 50;
/// Enemy ships within this of the raider nearest home count as one raid, and a raid of at least
/// this many ships that outweighs the ships at home calls the fleet back (2026-11-25).
const RAID_GATHER_UNITS: i32 = 1_500;
const RAID_SHIPS: usize = 3;
/// How far outside a coastal target's defenses the ships that cannot outrange them wait (2026-11-25).
const STANDOFF_MARGIN_UNITS: i32 = 300;
const LARGEST_FLEET: usize = 12;

impl AiBrain {
    /// Finds, once, the water nearest the enemy's start, where fleets go, and the water near
    /// home where naval factories fit: only water that ships can sail from to the enemy's, never
    /// a pond or a cut-off strip behind an island, and nearest first, counting a quarter of the
    /// way on to the enemy as well, so that of two shores as near, it takes the one that faces
    /// them. Ties go by the cell as seen on the plan, so that both sides of a mirrored map choose
    /// mirrored spots. Nothing, on a map without water.
    pub(super) fn plan_naval(&self, world: &SimWorld) -> NavalPlan {
        if !world.terrain.has_water() {
            return NavalPlan { sites: Vec::new(), enemy_water: None, sea_distance: Vec::new() };
        }
        let factory = self.roster().naval_factory;
        let size = footprint(world, factory);
        let cells = world.terrain.cells_per_side() as u32;
        let plan_cell = |cell: (u32, u32), size: i32| self.flip_site(world, cell_i32(cell), size);
        let navigable = || (0..cells).flat_map(|y| (0..cells).map(move |x| (x, y))).filter(|&(x, y)| world.terrain.cell_is_navigable(x, y));
        let Some(enemy_water) = navigable().min_by_key(|&cell| (cell_center(cell).distance_squared(&self.enemy_home), plan_cell(cell, 1))) else {
            return NavalPlan { sites: Vec::new(), enemy_water: None, sea_distance: Vec::new() };
        };
        // Every cell ships can sail to from there.
        let index = |(x, y): (u32, u32)| (y * cells + x) as usize;
        let mut sailed = vec![false; (cells * cells) as usize];
        let mut queue = std::collections::VecDeque::from([enemy_water]);
        sailed[index(enemy_water)] = true;
        while let Some((x, y)) = queue.pop_front() {
            for next in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if world.terrain.cell_is_navigable(next.0, next.1) && !sailed[index(next)] {
                    sailed[index(next)] = true;
                    queue.push_back(next);
                }
            }
        }
        // How far every cell is from that water, outward from all of it at once.
        let mut sea_distance = vec![u16::MAX; (cells * cells) as usize];
        let mut queue: std::collections::VecDeque<usize> = sailed.iter().enumerate().filter(|&(_, &sea)| sea).map(|(at, _)| at).collect();
        for &at in &queue {
            sea_distance[at] = 0;
        }
        while let Some(at) = queue.pop_front() {
            let (x, y) = ((at as u32 % cells) as i32, (at as u32 / cells) as i32);
            for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                let (nx, ny) = (x + dx, y + dy);
                if (0..cells as i32).contains(&nx) && (0..cells as i32).contains(&ny) {
                    let next = (ny as u32 * cells + nx as u32) as usize;
                    if sea_distance[next] == u16::MAX {
                        sea_distance[next] = sea_distance[at] + 1;
                        queue.push_back(next);
                    }
                }
            }
        }
        let reach = wide_mul(fp_int(NAVAL_REACH_UNITS), fp_int(NAVAL_REACH_UNITS));
        // Each candidate with how far it is, its cell on the plan for ties, and its cell.
        type Candidate = (Fp, (i32, i32), (u32, u32));
        let mut sites: Vec<Candidate> = Vec::new();
        for (x, y) in navigable().filter(|&cell| sailed[index(cell)]) {
            // A site is named by its corner, and measured from its middle: the true middle, on
            // the line between cells for a site an even number of cells across. Measured from
            // the middle of the cell past it, a site and its mirror image were not the same
            // distance from their own sides' homes, and the sides chose different shores.
            let half = size * TERRAIN_CELL_UNITS / 2;
            let middle = Vec2Fp::new(fp_int(x as i32 * TERRAIN_CELL_UNITS + half), fp_int(y as i32 * TERRAIN_CELL_UNITS + half));
            let (from_home, to_enemy) = (middle.distance_squared(&self.home), middle.distance_squared(&self.enemy_home));
            if from_home <= reach && from_home < to_enemy && world.can_place(factory, x, y) {
                sites.push((sqrt_wide(from_home) + sqrt_wide(to_enemy) / 4, plan_cell((x, y), size), (x, y)));
            }
        }
        sites.sort_unstable();
        NavalPlan { sites: sites.into_iter().map(|(_, _, cell)| cell).collect(), enemy_water: Some(cell_center(enemy_water)), sea_distance }
    }

    /// Whether guns that reach `reach` can hit something at `at` from water the fleet can sail to:
    /// a diagonal step taken at its longest, and a cell's breadth more, so that nothing counted in
    /// reach is out of it.
    fn reachable_from_sea(&self, world: &SimWorld, at: Vec2Fp, reach: Fp) -> bool {
        let Some(plan) = self.naval_plan.as_ref().filter(|plan| !plan.sea_distance.is_empty()) else {
            return false;
        };
        let (x, y) = world.terrain.unit_cell_of(at);
        let steps = plan.sea_distance[y * world.terrain.cells_per_side() + x];
        steps != u16::MAX && i64::from(steps) * i64::from(TERRAIN_CELL_UNITS) * 3 / 2 + i64::from(TERRAIN_CELL_UNITS) <= reach.to_num::<i64>()
    }

    /// The enemy structure a fleet at `from` goes for, with guns that reach `reach`, in the order
    /// a player would (the user's, 2026-11-25): exposed materiel extractors first, which cruisers
    /// reach far inland; then the naval headquarters, the yard the rest upgrade from; then the
    /// other yards and launchers; then the base. Of each kind, the nearest. Only where it outranges
    /// every known defense that could fire back: frigates that closed on yards under torpedo
    /// launchers were sunk for nothing, and a Naval AI that had won on an islands map lost there
    /// every time (2026-11-25). Walls are left alone.
    fn coastal_target<'a>(&self, world: &SimWorld, sightings: &'a [Sighting], from: Vec2Fp, reach: Fp) -> Option<&'a Sighting> {
        let blueprint = |id: SimId| world.unit_entity(id).and_then(|entity| world.ecs.get::<&Blueprinted>(entity).ok().map(|unit| world.blueprints.get(unit.0)));
        // 0 an extractor, 1 the naval headquarters, 2 anything else on the water, 3 the base.
        let order = |enemy: &Sighting| match blueprint(enemy.id) {
            Some(unit) if unit.key.starts_with("mass_extractor") => 0,
            Some(unit) if unit.factory_kind == Some(FactoryKind::Naval) && !unit.support => 1,
            _ if enemy.is_naval => 2,
            _ => 3,
        };
        let wall = |id: SimId| blueprint(id).is_some_and(|unit| unit.key.starts_with("wall"));
        sightings
            .iter()
            .filter(|enemy| enemy.is_structure && !enemy.is_air && !wall(enemy.id))
            .filter(|enemy| self.reachable_from_sea(world, enemy.position, reach))
            .filter(|enemy| defended_reach(world, sightings, enemy.position) < reach)
            .min_by_key(|enemy| (order(enemy), enemy.position.distance_squared(&from), enemy.id))
    }

    /// Whether land units can walk from home to the enemy's start, over the ground alone: walls
    /// and buildings come and go, and are the pathfinder's to get round.
    pub(super) fn plan_land_route(&self, world: &SimWorld) -> bool {
        let Some(grid) = world.terrain.cost_grid(MoveClass::Land) else {
            return true;
        };
        let cells = world.terrain.cells_per_side();
        let (from, to) = (world.terrain.unit_cell_of(self.home), world.terrain.unit_cell_of(self.enemy_home));
        let open = |x: usize, y: usize| grid[y * cells + x] != crate::sim::terrain::COST_IMPASSABLE;
        if !open(from.0, from.1) || !open(to.0, to.1) {
            return true;
        }
        let mut seen = vec![false; cells * cells];
        let mut queue = std::collections::VecDeque::from([from]);
        seen[from.1 * cells + from.0] = true;
        while let Some((x, y)) = queue.pop_front() {
            if (x, y) == to {
                return true;
            }
            for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if nx < cells && ny < cells && !seen[ny * cells + nx] && open(nx, ny) {
                    seen[ny * cells + nx] = true;
                    queue.push_back((nx, ny));
                }
            }
        }
        false
    }

    /// Where new ships wait: the water off the first naval site, on the way to where the fleet
    /// goes. Measured from the site's true middle, so that the two sides' ships leave their
    /// yards as mirror images: they once made for the middle of the site's corner cell, which
    /// for one side was the corner toward the enemy and for the other the corner away.
    pub(super) fn naval_rally(&self, world: &SimWorld) -> Option<Vec2Fp> {
        let plan = self.naval_plan.as_ref()?;
        let &(x, y) = plan.sites.first()?;
        let half = footprint(world, self.roster().naval_factory) * TERRAIN_CELL_UNITS / 2;
        let middle = Vec2Fp::new(fp_int(x as i32 * TERRAIN_CELL_UNITS + half), fp_int(y as i32 * TERRAIN_CELL_UNITS + half));
        let toward = plan.enemy_water.map_or(Vec2Fp::ZERO, |water| (water - middle).normalized());
        (0..=4).rev().map(|step| middle + toward.scaled(fp_int(half + step * 40))).find(|&at| world.terrain.passable_for(MoveClass::Naval, at)).or(Some(middle))
    }

    /// The fleet meets enemy ships that come near home, and otherwise sets out, once it is big
    /// enough, for the water nearest the enemy's start, shelling whatever it finds there.
    ///
    /// In sudden death, when everything goes for the enemy commander, the fleet goes for it too
    /// while it is under the sea, where only ships can hit it: a commander that had set out
    /// across the seabed, and stopped there once the one it was after went under as well, stood
    /// in mid-sea for minutes with the enemy's fleet at anchor off its base.
    pub(super) fn command_fleet(&mut self, world: &SimWorld, forces: &Forces, sightings: &[Sighting], commands: &mut Vec<SimCommand>) {
        let haste = if self.land_route { 0 } else { NO_LAND_ROUTE_HASTE_TICKS };
        let sudden_death = world.current_tick >= (SUDDEN_DEATH_TICKS - haste).max(self.skill.commander_push_ticks);
        if sudden_death && self.skill.attacks && !forces.fleet.is_empty() {
            let under_the_sea = self
                .enemy_commander(world)
                .and_then(|id| world.unit_position(id))
                .map(|at| at.xy())
                .filter(|&at| world.terrain.height_at(at) < world.terrain.water_level());
            if let Some(goal) = under_the_sea {
                // Those under way are sent again every so often, as the army is, and the idle at once.
                let going = if world.current_tick.is_multiple_of(SUDDEN_DEATH_REAIM_TICKS) { &forces.fleet } else { &forces.idle_naval };
                if !going.is_empty() {
                    commands.push(SimCommand::AttackMove { units: going.clone(), goal });
                }
                return;
            }
        }
        let Some(enemy_water) = self.naval_plan.as_ref().map(|plan| plan.enemy_water) else {
            return;
        };
        let position = |id: SimId| world.unit_position(id).map(|at| at.xy());
        // Out on the attack: nearer the enemy's start than its own.
        let out = |id: &SimId| position(*id).is_some_and(|at| at.distance_squared(&self.enemy_home) < at.distance_squared(&self.home));
        let (out_fleet, home_fleet): (Vec<SimId>, Vec<SimId>) = forces.fleet.iter().copied().partition(out);
        let idle_home: Vec<SimId> = forces.idle_naval.iter().copied().filter(|id| !out(id)).collect();
        let idle_out: Vec<SimId> = forces.idle_naval.iter().copied().filter(out).collect();

        // Raiders near home that the fleet can hit from the sea, ships or not: hovercraft landing
        // on its shore took a Naval AI's yards and base while its fleet held the enemy's sea
        // (2026-11-25). Idle ships at home meet them, and those out keep on.
        let guard_reach = fleet_reach(world, &home_fleet).max(fp_int(GUARD_REACH_UNITS));
        let reach = fp_int(NAVAL_REACH_UNITS);
        let threat = sightings
            .iter()
            .filter(|enemy| !enemy.is_air && enemy.position.distance_squared(&self.home) <= wide_mul(reach, reach))
            .filter(|enemy| enemy.is_naval || self.reachable_from_sea(world, enemy.position, guard_reach))
            .min_by_key(|enemy| (enemy.position.distance_squared(&self.home), enemy.id));
        // On the first look in each spell, whatever the brain's pace.
        let spell = |ticks: u32| world.current_tick % ticks < self.skill.think_interval;
        // What a ship costs, in mass, to weigh a raid against the ships at home.
        let worth = |id: SimId| world.unit_entity(id).and_then(|entity| world.ecs.get::<&Blueprinted>(entity).ok()).map_or(Res::ZERO, |unit| world.blueprints.get(unit.0).mass);
        let mut raided = false;
        if let Some(enemy) = threat.filter(|enemy| enemy.is_naval && !enemy.is_structure) {
            // Enemy ships at home: every ship there turns to meet them, busy or not, as every idle
            // ship once did; those just setting out, or gathering, sailed on past raiders that
            // sank the yards behind them, and the Naval AI never reached T2 (2026-11-25). And a
            // raid big enough to outweigh them calls the whole fleet back. A lone raider is left
            // to the ships at home and the next ones off the line.
            let around = fp_int(RAID_GATHER_UNITS);
            let raiders: Vec<SimId> = sightings
                .iter()
                .filter(|other| other.is_naval && !other.is_structure && !other.is_air && other.position.distance_squared(&enemy.position) <= wide_mul(around, around))
                .map(|other| other.id)
                .collect();
            let raid = raiders.iter().fold(Res::ZERO, |sum, &id| sum + worth(id));
            let at_home = home_fleet.iter().fold(Res::ZERO, |sum, &id| sum + worth(id));
            let recall = raiders.len() >= RAID_SHIPS && raid > at_home && !out_fleet.is_empty();
            let units = if recall { forces.fleet.clone() } else { home_fleet.clone() };
            if !units.is_empty() && (spell(FLEET_IDLE_TICKS) || !idle_home.is_empty()) {
                commands.push(SimCommand::AttackMove { units, goal: enemy.position });
            }
            if recall {
                return;
            }
            raided = true;
        }
        if raided {
            // Met above.
        } else if let Some(enemy) = threat.filter(|_| !idle_home.is_empty()) {
            commands.push(SimCommand::AttackMove { units: idle_home, goal: enemy.position });
        } else if self.skill.attacks && idle_home.len() >= self.fleet_size {
            // The idle ships at home set out in waves, as before. None is held back as a guard:
            // new ships come to the yards anyway and meet raiders from there, and a quarter of a
            // small fleet held home lost the rest of it its fights at sea (2026-11-25).
            self.send_fleet(world, sightings, &idle_home, enemy_water, commands);
            self.fleet_size = (self.fleet_size + 2).min(LARGEST_FLEET);
        }
        // Ships out on the attack go for coastal targets, one after another: the idle at once, now
        // and then, and all of them every so often, so that none waits on a target it cannot reach.
        // They once anchored off the water nearest the enemy's start and shelled only what was in
        // range there, and a fleet that ruled the sea took nothing ashore.
        let going = if spell(FLEET_RETARGET_TICKS) { out_fleet } else if spell(FLEET_IDLE_TICKS) { idle_out } else { Vec::new() };
        if !going.is_empty() && self.skill.attacks {
            self.send_fleet(world, sightings, &going, enemy_water, commands);
        }
    }

    /// Sends ships at the best coastal target from where they are, each armed one closing to its
    /// own reach, and the rest with them; or, with none known yet, to the water nearest the enemy's
    /// start, which shows them its shore.
    fn send_fleet(&self, world: &SimWorld, sightings: &[Sighting], ships: &[SimId], enemy_water: Option<Vec2Fp>, commands: &mut Vec<SimCommand>) {
        let positions: Vec<Vec2Fp> = ships.iter().filter_map(|&id| world.unit_position(id).map(|at| at.xy())).collect();
        if positions.is_empty() {
            return;
        }
        let count = positions.len() as i32;
        let sum = positions.iter().fold((0_i64, 0_i64), |(x, y), at| (x + i64::from(at.x.to_bits()), y + i64::from(at.y.to_bits())));
        let middle = Vec2Fp::new(Fp::from_bits((sum.0 / i64::from(count)) as i32), Fp::from_bits((sum.1 / i64::from(count)) as i32));
        match self.coastal_target(world, sightings, middle, fleet_reach(world, ships)) {
            Some(target) => {
                // Those that outrange its defenses close to their own reach and fire; the rest wait
                // just outside the defenses' reach, toward where the fleet is.
                let defended = defended_reach(world, sightings, target.position);
                let (shooters, escorts): (Vec<SimId>, Vec<SimId>) = ships.iter().copied().partition(|&id| defended == Fp::ZERO || fleet_reach(world, &[id]) > defended);
                if !escorts.is_empty() {
                    let away = (middle - target.position).normalized();
                    let standoff = target.position + away.scaled(defended + fp_int(STANDOFF_MARGIN_UNITS));
                    commands.push(SimCommand::AttackMove { units: escorts, goal: standoff });
                }
                if !shooters.is_empty() {
                    commands.push(SimCommand::AttackMove { units: shooters.clone(), goal: target.position });
                    // Not submarines under the water, whose deck guns fire only on the surface: told to
                    // attack something ashore, they lay off it and never fired (2026-12-31).
                    let dived = |id: SimId| {
                        let submarine = world.unit_entity(id).is_some_and(|entity| world.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.move_class == MoveClass::Submarine));
                        submarine && world.surfaced.binary_search(&id).is_err()
                    };
                    let units: Vec<SimId> = shooters.into_iter().filter(|&id| !dived(id)).collect();
                    if !units.is_empty() {
                        commands.push(SimCommand::Attack { units, target: target.id });
                    }
                }
            }
            None => {
                if let Some(goal) = enemy_water {
                    commands.push(SimCommand::AttackMove { units: ships.to_vec(), goal });
                }
            }
        }
    }
}

/// The longest reach of the ships' guns at what stands on the ground or the water, not torpedoes
/// or anti-air (2026-11-25).
fn fleet_reach(world: &SimWorld, ships: &[SimId]) -> Fp {
    ships
        .iter()
        .filter_map(|&id| world.unit_entity(id))
        .filter_map(|entity| world.ecs.get::<&Blueprinted>(entity).ok().map(|unit| unit.0))
        .flat_map(|blueprint| {
            let unit = world.blueprints.get(blueprint);
            unit.weapon.into_iter().chain(unit.extra_weapons.iter().copied()).filter(|weapon| matches!(weapon.targets, Targets::Ground | Targets::Both)).map(|weapon| weapon.range)
        })
        .max()
        .unwrap_or(Fp::ZERO)
}

/// The longest reach of the known enemy defenses that could fire on ships off `at`: structures with
/// a gun or torpedoes that reach that far, from where they stand (2026-11-25). A fleet must outrange
/// them to shell `at` without reply.
fn defended_reach(world: &SimWorld, sightings: &[Sighting], at: Vec2Fp) -> Fp {
    sightings
        .iter()
        .filter(|enemy| enemy.is_structure)
        .filter_map(|enemy| {
            let entity = world.unit_entity(enemy.id)?;
            let unit = world.blueprints.get(world.ecs.get::<&Blueprinted>(entity).ok()?.0);
            let range = unit.weapon.into_iter().chain(unit.extra_weapons.iter().copied()).filter(|weapon| !matches!(weapon.targets, Targets::Air)).map(|weapon| weapon.range).max()?;
            (enemy.position.distance_squared(&at) <= wide_mul(range, range)).then_some(range)
        })
        .max()
        .unwrap_or(Fp::ZERO)
}
