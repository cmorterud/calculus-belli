//! Putting units and structures on the map: what a blueprint spawns as and which parts it comes
//! with, where a structure may stand, and what makes way for it.

use super::*;
use crate::sim::flowfield::clearance_for_radius;

/// A new site starts with this share of its health, so that it exists to be shot at.
const SITE_STARTING_HEALTH_PERMILLE: i32 = 10;

impl SimWorld {
    pub(super) fn cell_index(&self, cell_x: u32, cell_y: u32) -> u32 {
        cell_y * self.terrain.cells_per_side() as u32 + cell_x
    }

    /// What spawning a blueprint for a team's first player makes.
    pub fn blueprint_spawn(&self, blueprint: BlueprintId, team: Team, position: Vec2Fp) -> UnitSpawn {
        self.blueprint_spawn_for(blueprint, self.first_player(team), position)
    }

    /// What spawning a blueprint for a player makes.
    pub fn blueprint_spawn_for(&self, blueprint: BlueprintId, owner: PlayerId, position: Vec2Fp) -> UnitSpawn {
        let unit = self.blueprints.get(blueprint);
        let weapon = unit.weapon;
        UnitSpawn {
            position,
            team: self.players[owner.index()],
            owner,
            max_speed: unit.speed,
            radius: unit.radius,
            health: unit.health,
            range: weapon.map_or(Fp::ZERO, |weapon| weapon.range),
            reload_ticks: weapon.map_or(0, |weapon| weapon.reload_ticks),
            projectile_speed: weapon.map_or(Fp::ZERO, |weapon| weapon.projectile_speed),
            projectile_damage: weapon.map_or(Fp::ZERO, |weapon| weapon.damage),
            projectile_splash: weapon.map_or(Fp::ZERO, |weapon| weapon.splash_radius),
            is_structure: unit.is_structure(),
            vision: unit.vision,
        }
    }

    /// The player a unit belongs to.
    pub(in crate::sim) fn owner_of(&self, entity: hecs::Entity) -> PlayerId {
        self.ecs.get::<&UnitStats>(entity).expect("units have stats").owner
    }

    /// Spawns a finished mobile unit, for its team's first player.
    pub fn spawn_mobile(&mut self, blueprint: BlueprintId, team: Team, position: Vec2Fp) -> SimId {
        self.spawn_mobile_for(blueprint, self.first_player(team), position)
    }

    /// Spawns a finished mobile unit for a player.
    pub fn spawn_mobile_for(&mut self, blueprint: BlueprintId, owner: PlayerId, position: Vec2Fp) -> SimId {
        self.spawn_mobile_inner(blueprint, owner, position, false)
    }

    /// `in_bay`: spawned in a factory's bay, where it could not otherwise be, to drive out.
    pub(super) fn spawn_mobile_inner(&mut self, blueprint: BlueprintId, owner: PlayerId, position: Vec2Fp, in_bay: bool) -> SimId {
        // Each faction fields its own copy of a unit its tempo applies to (`data/factions.toml`).
        let blueprint = self.blueprints.variant(blueprint, self.faction_of(owner));
        let spawn = self.blueprint_spawn_for(blueprint, owner, position);
        let move_class = self.blueprints.get(blueprint).move_class();
        let id = if in_bay { self.spawn_unit_anywhere(spawn, move_class) } else { self.spawn_unit_as(spawn, move_class) };
        let entity = self.find_unit(id).expect("just spawned").1;
        match move_class {
            super::super::components::MoveClass::Submarine => self.submarines.push((id, entity)),
            super::super::components::MoveClass::Seabed => self.seabed_walkers.push((id, entity)),
            _ => {}
        }
        self.attach_blueprint_parts(id, entity, blueprint);
        if move_class == super::super::components::MoveClass::Submarine && !self.blueprints.get(blueprint).fires_under_water() {
            // Its guns fire only on the surface: it comes out there, and dives on order.
            self.apply_production_command(&SimCommand::SetSurfaced { units: vec![id], surfaced: true });
        }
        if self.blueprints.get(blueprint).is_commander() {
            self.commanders[owner.index()] = Some(id);
        }
        self.economy_dirty = true;
        id
    }

    /// Whether a structure could start at a cell right now.
    pub fn can_place(&self, blueprint: BlueprintId, cell_x: u32, cell_y: u32) -> bool {
        let unit = self.blueprints.get(blueprint);
        let size = u32::from(unit.footprint);
        if size == 0 {
            return false;
        }
        if unit.requires_deposit && !self.deposits.contains(&(cell_x, cell_y)) {
            return false;
        }
        if unit.requires_vent && !self.vents.contains(&(cell_x + size / 2, cell_y + size / 2)) {
            return false;
        }
        for y in cell_y..cell_y + size {
            for x in cell_x..cell_x + size {
                // A structure on the water needs deep water under all of it, and one on land, land.
                let open = if unit.on_water { self.terrain.cell_is_navigable(x, y) } else { self.terrain.cell_is_open(x, y) };
                // A factory's aprons are open to drive over, but not to build on.
                if !open || self.is_built_on(x, y) {
                    return false;
                }
                // Deposits are saved for extractors, and vents for geothermal plants.
                if !unit.requires_deposit && self.deposits.contains(&(x, y)) {
                    return false;
                }
                if !unit.requires_vent && self.vents.contains(&(x, y)) {
                    return false;
                }
            }
        }
        // A T4 unit raised in a clearing it was too wide to leave stood there for the whole match.
        !unit.field_built || self.terrain.has_way_off_site(unit.move_class(), clearance_for_radius(unit.radius), cell_x, cell_y, size)
    }

    /// Whether a structure takes up a cell, a factory's open aprons included.
    pub fn is_built_on(&self, cell_x: u32, cell_y: u32) -> bool {
        self.occupancy.contains_key(&self.cell_index(cell_x, cell_y))
    }

    /// Whether anything of a team's stands on a cell.
    pub fn stands_on(&self, team: Team, cell_x: u32, cell_y: u32) -> bool {
        self.occupancy.get(&self.cell_index(cell_x, cell_y)).and_then(|&id| self.find_unit(id)).is_some_and(|(_, entity)| self.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| stats.team == team))
    }

    /// Adds a tree or a rock to the map. A tree is always the same size, and a rock holds
    /// mass in proportion to its radius.
    pub fn spawn_scenery(&mut self, kind: WreckKind, position: Vec2Fp, rock_radius: Fp) -> SimId {
        let (mass, energy, radius) = match kind {
            WreckKind::Tree => (Res::from_num(TREE_MASS), Res::from_num(TREE_ENERGY), fp_int(TREE_RADIUS_UNITS)),
            WreckKind::Rock => (fp_to_res(rock_radius) * ROCK_MASS_PER_RADIUS, Res::ZERO, rock_radius),
            WreckKind::Debris => panic!("debris comes from destroyed units"),
        };
        let id = self.next_id();
        let entity = self.ecs.spawn((id, Wreck { mass, energy, position, radius, kind, health: Fp::ZERO }));
        self.wrecks.push((id, entity));
        id
    }

    /// Whether a wreck, tree or rock reaches onto a structure's ground. One that only meets its
    /// edge, as a destroyed neighbor's does, is beside it.
    fn reaches_onto(wreck: &Wreck, cell_x: u32, cell_y: u32, size: u32) -> bool {
        let cell = fp_int(TERRAIN_CELL_UNITS);
        let inside = |value: Fp, first: u32| value + wreck.radius > cell * first as i32 && value - wreck.radius < cell * (first + size) as i32;
        inside(wreck.position.x, cell_x) && inside(wreck.position.y, cell_y)
    }

    /// What a builder has to reclaim before it can start a structure at a cell: the nearest to
    /// `here` of the debris, trees and rocks that the structure would touch. `None` if there is
    /// nothing, or the structure could not start there anyway. Debris still falling through the
    /// air is not in the way, and nor is any on the sea floor well under a structure that floats.
    pub(super) fn wreck_in_the_way(&self, blueprint: BlueprintId, cell_x: u32, cell_y: u32, here: Vec2Fp) -> Option<(SimId, hecs::Entity)> {
        if !self.can_place(blueprint, cell_x, cell_y) {
            return None;
        }
        let unit = self.blueprints.get(blueprint);
        let size = u32::from(unit.footprint);
        self.wrecks
            .iter()
            .filter_map(|&(id, entity)| {
                let wreck = self.ecs.get::<&Wreck>(entity).expect("wreck list only holds wrecks");
                if !Self::reaches_onto(&wreck, cell_x, cell_y, size) || self.wreck_in_the_air(entity) {
                    return None;
                }
                if unit.on_water && self.wreck_height(entity, &wreck) + wreck.radius / 2 < self.terrain.water_level() {
                    return None;
                }
                Some((wreck.position.distance_squared(&here), id, entity))
            })
            .min_by_key(|&(distance, id, _)| (distance, id))
            .map(|(_, id, entity)| (id, entity))
    }

    /// Trees and rocks on the ground of a structure placed without a builder, by a scenario or a
    /// test, are cleared, and the team gets what they held. Debris stays where it is. A builder
    /// has reclaimed all of it by the time it places one (`wreck_in_the_way`).
    fn clear_scenery(&mut self, owner: PlayerId, cell_x: u32, cell_y: u32, size: u32) {
        let mut cleared = Vec::new();
        for &(id, entity) in &self.wrecks {
            let wreck = *self.ecs.get::<&Wreck>(entity).expect("wreck list only holds wrecks");
            if wreck.kind.is_scenery() && Self::reaches_onto(&wreck, cell_x, cell_y, size) {
                cleared.push((id, entity, wreck));
            }
        }
        let economy = &mut self.economies[owner.index()];
        for &(_, _, wreck) in &cleared {
            economy.mass = (economy.mass + wreck.mass).min(economy.mass_capacity);
            economy.energy = (economy.energy + wreck.energy).min(economy.energy_capacity);
        }
        for (id, entity, _) in cleared {
            self.ecs.despawn(entity).expect("wreck list only holds live wrecks");
            self.wrecks.retain(|wreck| wreck.0 != id);
        }
    }

    /// Starts a structure at a cell. It occupies the ground right away.
    pub fn spawn_site(&mut self, blueprint: BlueprintId, team: Team, cell_x: u32, cell_y: u32) -> Option<SimId> {
        self.place_structure(blueprint, self.first_player(team), cell_x, cell_y, false)
    }

    /// Starts a structure at a cell for a player.
    pub fn spawn_site_for(&mut self, blueprint: BlueprintId, owner: PlayerId, cell_x: u32, cell_y: u32) -> Option<SimId> {
        self.place_structure(blueprint, owner, cell_x, cell_y, false)
    }

    /// Places a finished structure, for scenarios and tests.
    pub fn spawn_finished_structure(&mut self, blueprint: BlueprintId, team: Team, cell_x: u32, cell_y: u32) -> Option<SimId> {
        self.place_structure(blueprint, self.first_player(team), cell_x, cell_y, true)
    }

    /// Places a finished structure for a player, for scenarios and tests.
    pub fn spawn_finished_structure_for(&mut self, blueprint: BlueprintId, owner: PlayerId, cell_x: u32, cell_y: u32) -> Option<SimId> {
        self.place_structure(blueprint, owner, cell_x, cell_y, true)
    }

    fn place_structure(&mut self, blueprint: BlueprintId, owner: PlayerId, cell_x: u32, cell_y: u32, finished: bool) -> Option<SimId> {
        if !self.can_place(blueprint, cell_x, cell_y) {
            return None;
        }
        if self.blueprints.get(blueprint).field_built {
            return Some(self.place_field_site(blueprint, owner, cell_x, cell_y, finished));
        }
        let size = u32::from(self.blueprints.get(blueprint).footprint);
        self.clear_scenery(owner, cell_x, cell_y, size);
        let center = cell_center(cell_x, cell_y, size);
        let spawn = self.blueprint_spawn_for(blueprint, owner, center);
        // A structure on the water floats on it, as ships do.
        let class = if self.blueprints.get(blueprint).on_water { super::super::components::MoveClass::Naval } else { super::super::components::MoveClass::Land };
        let id = self.spawn_unit_as(spawn, class);
        let entity = self.find_unit(id).expect("just spawned").1;
        self.attach_blueprint_parts(id, entity, blueprint);
        self.ecs
            .insert(entity, (Footprint { cell_x, cell_y, size }, Adjacency::default()))
            .expect("entity was just spawned");
        self.structures.push((id, entity));
        // The ground before a land factory's doors stays open, so that units can come out of it and
        // go between it and whatever it touches.
        let apron = self.blueprints.get(blueprint).apron_cells();
        self.terrain.set_structure_columns(cell_x + apron, cell_y, size - 2 * apron, size, true);
        self.flow_field.invalidate_cells(cell_x, cell_y, size);
        self.move_units_off(cell_x, cell_y, size);
        for y in cell_y..cell_y + size {
            for x in cell_x..cell_x + size {
                let cell = self.cell_index(x, y);
                self.occupancy.insert(cell, id);
            }
        }
        if finished {
            self.economy_dirty = true;
        } else {
            let mut health = self.ecs.get::<&mut Health>(entity).expect("units have health");
            // In wide numbers: a T4 structure's health times the permille would overflow Fp.
            let starts = i64::from(health.max.to_bits()) * i64::from(SITE_STARTING_HEALTH_PERMILLE) / 1000;
            health.current = Fp::from_bits(starts as i32).max(Fp::ONE);
            drop(health);
            self.ecs.get::<&mut Combat>(entity).expect("units have combat").enabled = false;
            self.ecs.insert_one(entity, Construction { progress: Res::ZERO }).expect("entity was just spawned");
            self.tell_of_game_ender(entity, false);
        }
        Some(id)
    }

    /// Tells everyone of a T4 structure begun or finished.
    pub(super) fn tell_of_game_ender(&mut self, entity: hecs::Entity, finished: bool) {
        let Ok(blueprint) = self.ecs.get::<&Blueprinted>(entity).map(|unit| unit.0) else { return };
        if self.blueprints.get(blueprint).is_game_ender() {
            let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;
            self.game_ender_news.push(super::super::world::GameEnderNews { team, blueprint: self.blueprints.base(blueprint).0, finished });
        }
    }

    /// Starts a unit too big for a factory where builders raise it (`Blueprint::field_built`): the
    /// unit itself, held still and unarmed as a structure's site is, on a footprint of cells that
    /// the ground keeps clear until it is finished, when it walks off.
    fn place_field_site(&mut self, blueprint: BlueprintId, owner: PlayerId, cell_x: u32, cell_y: u32, finished: bool) -> SimId {
        let size = u32::from(self.blueprints.get(blueprint).footprint);
        self.clear_scenery(owner, cell_x, cell_y, size);
        self.move_units_off(cell_x, cell_y, size);
        let center = cell_center(cell_x, cell_y, size);
        let id = self.spawn_mobile_inner(blueprint, owner, center, true);
        let entity = self.find_unit(id).expect("just spawned").1;
        self.set_down(entity);
        if finished {
            return id;
        }
        self.ecs.insert_one(entity, Footprint { cell_x, cell_y, size }).expect("entity was just spawned");
        self.terrain.set_structure_cells(cell_x, cell_y, size, true);
        self.flow_field.invalidate_cells(cell_x, cell_y, size);
        for y in cell_y..cell_y + size {
            for x in cell_x..cell_x + size {
                let cell = self.cell_index(x, y);
                self.occupancy.insert(cell, id);
            }
        }
        let mut health = self.ecs.get::<&mut Health>(entity).expect("units have health");
        // Divided first: a T4 unit's health times the permille would overflow Fp.
        health.current = (health.max / 1000 * SITE_STARTING_HEALTH_PERMILLE).max(Fp::ONE);
        drop(health);
        self.ecs.get::<&mut Combat>(entity).expect("units have combat").enabled = false;
        self.ecs.insert_one(entity, Construction { progress: Res::ZERO }).expect("entity was just spawned");
        // Held still until it is finished, as a stunned unit is.
        self.mark_disabled(id, entity);
        id
    }

    /// Stands an aircraft raised in the field on the ground, landed, rather than in the air where a
    /// factory's start: what hits ground units hits it, and it takes off once it is finished and
    /// has somewhere to go (the design owner, 2027-01-02). Anything else is left as it is.
    fn set_down(&mut self, entity: hecs::Entity) {
        let Ok(mut flight) = self.ecs.get::<&mut Flight>(entity) else { return };
        (flight.altitude, flight.speed) = (Fp::ZERO, Fp::ZERO);
        let radius = self.ecs.get::<&UnitStats>(entity).expect("units have stats").radius;
        let mut position = self.ecs.get::<&mut Position>(entity).expect("units have positions");
        position.0.z = super::super::air::flying_height(&self.terrain, position.0.xy(), radius);
    }

    /// A field site finished: its ground is open again, and it may move.
    pub(super) fn release_field_site(&mut self, id: SimId, entity: hecs::Entity) {
        if let Ok(footprint) = self.ecs.remove_one::<Footprint>(entity) {
            self.clear_footprint(footprint);
        }
        self.release_disabled(id, entity);
    }

    /// Moves every unit standing on a structure's new footprint off it, to the nearest open ground
    /// beside it. One left there was walled in: an engineer coming out of a factory, onto the spot
    /// where the commander began a generator, could not take a step, and its order to the rally
    /// point was given up as unreachable.
    ///
    /// A unit exactly on the footprint's edge is beside it, not on it, whichever edge: counted
    /// as on it along the low edges and beside it along the high ones, an engineer waiting at
    /// its factory's exit, on a line between cells, was moved for one side of a mirrored map and
    /// left for the other. And a unit as near one side as another goes out toward the middle of
    /// the map, which turns with the map as the sides do.
    fn move_units_off(&mut self, cell_x: u32, cell_y: u32, size: u32) {
        let cell = fp_int(TERRAIN_CELL_UNITS);
        let (min_x, min_y) = (cell * cell_x as i32, cell * cell_y as i32);
        let (max_x, max_y) = (min_x + cell * size as i32, min_y + cell * size as i32);
        let inside = |at: Vec2Fp| at.x > min_x && at.x < max_x && at.y > min_y && at.y < max_y;
        let middle = fp_int(self.terrain.map_units() / 2);
        let trapped: Vec<(SimId, hecs::Entity)> = self
            .units
            .iter()
            .copied()
            .filter(|&(_, entity)| {
                let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
                !stats.is_structure && stats.move_class != super::super::components::MoveClass::Air && inside(self.ecs.get::<&Position>(entity).expect("units have positions").0.xy())
            })
            .collect();
        for (_, entity) in trapped {
            let (class, radius) = {
                let stats = self.ecs.get::<&UnitStats>(entity).expect("units have stats");
                (stats.move_class, stats.radius)
            };
            let here = self.ecs.get::<&Position>(entity).expect("units have positions").0.xy();
            let clear = radius + fp_int(2);
            // Out the nearest side, then the others; of two as near, the one toward the middle
            // of the map. Each with how far it is, and how far toward the middle it leads.
            let mut ways = [
                (here.x - min_x, here.x - middle, Vec2Fp::new(min_x - clear, here.y)),
                (max_x - here.x, middle - here.x, Vec2Fp::new(max_x + clear, here.y)),
                (here.y - min_y, here.y - middle, Vec2Fp::new(here.x, min_y - clear)),
                (max_y - here.y, middle - here.y, Vec2Fp::new(here.x, max_y + clear)),
            ];
            ways.sort_by_key(|way| (way.0, std::cmp::Reverse(way.1)));
            let spot = ways
                .iter()
                .map(|way| way.2)
                .find(|&spot| self.terrain.in_bounds(spot) && self.terrain.passable_for(class, spot))
                .or_else(|| super::super::flowfield::nearest_passable_cell_for(&self.terrain, class, here).map(|(x, y)| cell_center(x as u32, y as u32, 1)));
            let Some(spot) = spot else { continue };
            let height = self.ecs.get::<&Position>(entity).expect("units have positions").0.z;
            self.ecs.get::<&mut Position>(entity).expect("units have positions").0 = crate::math::fp::Vec3Fp::new(spot.x, spot.y, height);
            if let Ok(mut leaving) = self.ecs.get::<&mut super::super::components::LeavingFactory>(entity) {
                if inside(leaving.exit) {
                    leaving.exit = spot;
                }
            }
        }
    }

    fn attach_blueprint_parts(&mut self, id: SimId, entity: hecs::Entity, blueprint: BlueprintId) {
        let unit = self.blueprints.get(blueprint);
        let (power, range, is_factory) = (unit.build_power, unit.build_range, unit.is_factory());
        self.ecs.insert_one(entity, Blueprinted(blueprint)).expect("entity was just spawned");
        // Each side starts out facing the middle of the map, as it is drawn.
        let half = Fp::from_bits(2_896);
        let team = self.ecs.get::<&UnitStats>(entity).expect("units have stats").team;
        let facing = match team {
            Team::Blue => Vec2Fp::new(half, half),
            Team::Red => Vec2Fp::new(-half, -half),
        };
        if let (Some(rate), false) = (unit.turn_rate, unit.is_structure()) {
            let radius = fp_int(unit.turn_radius as i32);
            self.ecs.insert_one(entity, Turning::new(facing, rate, radius)).expect("entity was just spawned");
        }
        if let Some(discharge) = unit.discharge {
            let weapon = DischargeWeapon { def: discharge, ticks_until_ready: 0 };
            self.ecs.insert_one(entity, weapon).expect("entity was just spawned");
        }
        if let Some(flight) = unit.flight {
            self.ecs.insert_one(entity, Turning::new(facing, flight.turn_rate, Fp::ZERO)).expect("entity was just spawned");
            let airborne = Flight {
                elevation: flight.elevation,
                altitude: flight.elevation,
                speed: unit.speed,
                fuel: flight.fuel_ticks,
                max_fuel: flight.fuel_ticks,
                size: match unit.tier {
                    0 | 1 => 1,
                    2 => 2,
                    _ => 4,
                },
                refit: None,
                docked: false,
                pad: 0,
                waiting_since: u32::MAX,
                hovers: flight.hovers,
                hovering_since: u32::MAX,
                min_speed: flight.min_speed,
                dive: flight.dive,
                break_off: flight.break_off,
                breaking_off: false,
                breaking_off_ticks: 0,
                turn: Vec2Fp::new(Fp::ONE, Fp::ZERO),
                spot: None,
                move_landing: None,
            };
            self.ecs.insert_one(entity, airborne).expect("entity was just spawned");
            let mut position = self.ecs.get::<&mut Position>(entity).expect("units have positions");
            position.0.z = super::super::air::flying_height(&self.terrain, position.0.xy(), flight.elevation);
            drop(position);
            self.aircraft.push((id, entity));
        }
        match unit.weapon.map(|weapon| weapon.targets) {
            Some(targets @ (Targets::Air | Targets::Both)) => {
                let weapon = unit.weapon.expect("it has a weapon");
                let anti_air = AntiAir { also_ground: targets == Targets::Both, flak: weapon.kind == WeaponKind::Flak, homing: weapon.homing };
                self.ecs.insert_one(entity, anti_air).expect("entity was just spawned");
            }
            Some(targets @ (Targets::Naval | Targets::Submarines)) => {
                let torpedo = super::super::components::Torpedo { submarines_only: targets == Targets::Submarines };
                self.ecs.insert_one(entity, torpedo).expect("entity was just spawned");
            }
            Some(Targets::Ground) | None => {}
        }
        if unit.weapon.is_some_and(|weapon| weapon.kind == WeaponKind::Bomb) {
            self.ecs.insert_one(entity, BombBay).expect("entity was just spawned");
        }
        if !unit.extra_weapons.is_empty() {
            let extras = unit
                .extra_weapons
                .iter()
                .map(|weapon| super::super::components::ExtraWeapon {
                    range: weapon.range,
                    reload_ticks: weapon.reload_ticks,
                    ticks_until_ready: 0,
                    projectile_speed: weapon.projectile_speed,
                    damage: weapon.damage,
                    splash: weapon.splash_radius,
                    hits_air: matches!(weapon.targets, Targets::Air | Targets::Both),
                    hits_ground: matches!(weapon.targets, Targets::Ground | Targets::Both),
                    flak: weapon.kind == WeaponKind::Flak,
                    sets_up: weapon.setup_ticks > 0,
                    homing: weapon.homing,
                    torpedo: weapon.targets.is_torpedo(),
                    submarines_only: weapon.targets == Targets::Submarines,
                    missile_height: (weapon.kind == WeaponKind::TacticalMissile).then_some(weapon.cruise_height),
                    target: None,
                    turret: weapon.turn_rate.map(|rate| Turret::mounted(facing, rate, weapon.mount, weapon.aft, weapon.laid_for_range())),
                    arc: weapon.arc,
                    spread: weapon.spread,
                    min_range: weapon.min_range,
                    stun_ticks: weapon.stun_ticks,
                    salvo: weapon.salvo.map(super::super::components::Salvo::new),
                    broadside: weapon.broadside,
                    aimed: false,
                    due: false,
                    lobbed: weapon.lobbed,
                    spreads: unit.tier >= super::super::world::SPREAD_FIRE_TIER,
                    blocked: super::super::components::Blocked::NONE,
                })
                .collect();
            self.ecs.insert_one(entity, super::super::components::ExtraWeapons(extras)).expect("entity was just spawned");
        }
        if let Some(salvo) = unit.weapon.and_then(|weapon| weapon.salvo) {
            self.ecs.insert_one(entity, super::super::components::Salvo::new(salvo)).expect("entity was just spawned");
        }
        if let Some(weapon) = unit.weapon.filter(|weapon| !weapon.artillery && weapon.spread > Fp::ZERO) {
            self.ecs.insert_one(entity, super::super::components::Scatter(weapon.spread)).expect("entity was just spawned");
        }
        if let Some(weapon) = unit.weapon.filter(|weapon| weapon.artillery) {
            let artillery = super::super::components::Artillery { min_range: weapon.min_range, spread: weapon.spread, energy_per_shot: weapon.energy_per_shot, arc_permille: weapon.arc_permille, pierces_shields: weapon.pierces_shields, rings: weapon.rings };
            self.ecs.insert_one(entity, artillery).expect("entity was just spawned");
            if weapon.setup_ticks > 0 {
                self.ecs.insert_one(entity, super::super::components::Setup::packed(weapon.setup_ticks)).expect("entity was just spawned");
            }
        }
        if unit.weapon.is_some_and(|weapon| weapon.lobbed && !weapon.artillery) {
            self.ecs.insert_one(entity, super::super::components::HighArc).expect("entity was just spawned");
        }
        if let Some(arc) = unit.weapon.and_then(|weapon| weapon.arc) {
            self.ecs.insert_one(entity, super::super::components::NoseGun(arc)).expect("entity was just spawned");
        }
        if let Some(weapon) = unit.weapon.filter(|weapon| weapon.stun_ticks > 0) {
            self.ecs.insert_one(entity, super::super::components::StunWeapon(weapon.stun_ticks)).expect("entity was just spawned");
        }
        if let Some(weapon) = unit.weapon.filter(|weapon| weapon.kind == WeaponKind::Tractor) {
            let beam = super::super::components::TractorBeam { crush_ticks: weapon.crush_ticks.max(1), holding: None };
            self.ecs.insert_one(entity, beam).expect("entity was just spawned");
            self.tractors.push((id, entity));
        }
        if let Some((weapon, rate)) = unit.weapon.and_then(|weapon| Some((weapon, weapon.turn_rate?))) {
            self.ecs.insert_one(entity, Turret::mounted(facing, rate, weapon.mount, weapon.aft, weapon.laid_for_range())).expect("entity was just spawned");
        }
        if let Some(weapon) = unit.weapon.filter(|weapon| matches!(weapon.kind, WeaponKind::TacticalMissile | WeaponKind::StrategicMissile)) {
            let launcher = Launcher {
                strategic: weapon.kind == WeaponKind::StrategicMissile,
                cruise_height: weapon.cruise_height,
                stock: 0,
                inner_radius: weapon.inner_radius,
                inner_damage: weapon.inner_damage,
                automatic: weapon.automatic,
            };
            self.ecs.insert_one(entity, launcher).expect("entity was just spawned");
        }
        if unit.has_intel() {
            // Without upkeep, it works from the start. With upkeep, once it is first paid for.
            let intel = Intel { running: unit.upkeep == Res::ZERO, cloak_on: false, cloaked: false, stealthed: false, jamming: false };
            self.ecs.insert_one(entity, intel).expect("entity was just spawned");
            self.intel.push((id, entity));
        }
        if let Some(def) = unit.missile_defense {
            let defense = MissileDefense { strategic: def.strategic, range: def.range, reload_ticks: def.reload_ticks, mounts: def.mounts, ticks_until_ready: [0; super::super::components::MAX_DEFENSE_MOUNTS], stock: 0 };
            self.ecs.insert_one(entity, defense).expect("entity was just spawned");
            self.missile_defenses.push((id, entity));
        }
        if let Some(def) = unit.torpedo_defense {
            let defense = super::super::components::TorpedoDefense { range: def.range, reload_ticks: def.reload_ticks, ticks_until_ready: 0 };
            self.ecs.insert_one(entity, defense).expect("entity was just spawned");
            self.torpedo_defenses.push((id, entity));
        }
        if let Some(def) = unit.shield {
            let shield = Shield {
                radius: def.radius,
                height: def.height,
                health: def.health,
                max_health: def.health,
                regen_per_tick: def.regen_per_tick,
                recharging: 0,
                recharge_ticks: def.recharge_ticks,
                upkeep: def.upkeep,
            };
            self.ecs.insert_one(entity, shield).expect("entity was just spawned");
            self.shields.push((id, entity));
        }
        if unit.airfield.is_some() {
            self.airfields.push((id, entity));
        }
        if unit.transport.is_some() {
            self.ecs.insert_one(entity, super::super::components::Transport::default()).expect("entity was just spawned");
            self.transports.push((id, entity));
        }
        if is_factory {
            let factory = Factory { power, queue: Vec::new(), repeat: false, progress: Res::ZERO, rally: None, rally_route: Vec::new(), ferry: None, assisting: None };
            self.ecs.insert_one(entity, factory).expect("entity was just spawned");
            self.factories.push((id, entity));
        } else if let Some(missile) = unit.missile() {
            // A silo builds its missiles on a queue of its own, and helps nothing else.
            let queue = MissileQueue { power, missile, ordered: 0, repeat: false, progress: Res::ZERO };
            self.ecs.insert_one(entity, queue).expect("entity was just spawned");
            self.silos.push((id, entity));
        } else if power > Fp::ZERO && (!unit.is_structure() || unit.assists) {
            // A structure's build power only drives its own upgrades, but for an engineering
            // station's, which helps whatever is in reach.
            let arm_ticks = if unit.class == UnitClass::Engineer { ENGINEER_ARM_TICKS } else { 0 };
            self.ecs.insert_one(entity, Builder { power, range, tasks: Vec::new(), arm_ticks, arms: 0, arms_held: false, post: None, cut_off: Vec::new() }).expect("entity was just spawned");
            self.builders.push((id, entity));
        }
    }

    pub(in crate::sim) fn clear_footprint(&mut self, footprint: Footprint) {
        let Footprint { cell_x, cell_y, size } = footprint;
        self.terrain.set_structure_cells(cell_x, cell_y, size, false);
        self.flow_field.invalidate_cells(cell_x, cell_y, size);
        for y in cell_y..cell_y + size {
            for x in cell_x..cell_x + size {
                let cell = self.cell_index(x, y);
                self.occupancy.remove(&cell);
            }
        }
    }
}
