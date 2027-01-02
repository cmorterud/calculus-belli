//! Every armed unit of every faction, right-clicked onto every kind of target through the same
//! code a player's mouse goes through, and played out in the simulation (2027-01-02, after
//! Torpedo Bombers turned out to refuse a naval factory, which nothing had ever tried).
//!
//! Each pairing must either do damage, or be refused at the click for a reason written in
//! `cannot` or `EXCEPTIONS`. So it fails for an order refused that could have been carried out, for one
//! taken that comes to nothing, and for a new unit or weapon that does either.
//!
//! To add a target, add a line to `TARGETS`; a new unit is covered without touching this file.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use sim_engine::input::orders::{contact_target_kind, unit_target_kind, right_click_orders, right_click_target, Footing, PointerTarget, RightClick};
use sim_engine::input::reach::ReachMap;
use sim_engine::math::fp::{fp_int, Fp, Vec2Fp};
use sim_engine::render::camera::{Camera, HeightField};
use sim_engine::sim::blueprints::{Blueprint, BlueprintDb, BlueprintId, FactionId, Res, Targets, WeaponDef};
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::{Combat, Flight, Health, Launcher, MoveClass, PlayerId, SimId, Team, UnitStats};
use sim_engine::sim::config::{SimConfig, TerrainStyle};
use sim_engine::sim::terrain::{Terrain, HEIGHT_FRAC_BITS};
use sim_engine::sim::world::SimWorld;

const DUMMY_HEALTH: i32 = 400_000;
const SHORE_X: i32 = 5_000;
const CLUSTER_Y: i32 = 1_500;
const MAP: i32 = 20_480;

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

fn terrain() -> Terrain {
    let cells = (MAP / 20) as usize;
    let samples = cells + 1;
    let height = |x: usize, y: usize| {
        let (wx, wy) = (x as i32 * 20, y as i32 * 20);
        if (1_000..=SHORE_X).contains(&wx) && (1_000..=9_000).contains(&wy) { -50 } else { 20 }
    };
    let heights: Vec<i16> = (0..samples * samples).map(|index| (height(index % samples, index / samples) << HEIGHT_FRAC_BITS) as i16).collect();
    let blocked: Vec<bool> = (0..cells * cells)
        .map(|cell| {
            let (x, y) = (cell % cells, cell / cells);
            [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)].iter().any(|&(cx, cy)| height(cx, cy) < 0)
        })
        .collect();
    Terrain::from_heights(MAP, heights, &blocked, Fp::ZERO)
}

fn world(terrain: &Terrain, faction: FactionId) -> SimWorld {
    let config = SimConfig { map_units: MAP, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let mut world = SimWorld::with_terrain(config, 1, terrain.clone());
    world.prepare_map();
    world.set_faction(PlayerId(0), faction);
    for economy in &mut world.economies {
        for value in [&mut economy.base_mass_capacity, &mut economy.mass_capacity, &mut economy.base_energy_capacity, &mut economy.energy_capacity] {
            *value = Res::from_num(10_000_000);
        }
        economy.mass = Res::from_num(5_000_000);
        economy.energy = Res::from_num(5_000_000);
    }
    world
}

fn place(world: &mut SimWorld, blueprint: BlueprintId, team: Team, at: (i32, i32), site: bool) -> SimId {
    let def = world.blueprints.get(blueprint);
    if def.is_structure() {
        let half = u32::from(def.footprint) / 2;
        let (x, y) = (at.0 as u32 / 20 - half, at.1 as u32 / 20 - half);
        if site { world.spawn_site(blueprint, team, x, y) } else { world.spawn_finished_structure(blueprint, team, x, y) }.unwrap_or_else(|| panic!("no room"))
    } else {
        world.spawn_mobile(blueprint, team, point(at.0, at.1))
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum State { Still, Site, Flying, Surfaced }
const WATER: (i32, i32) = (4_860, CLUSTER_Y);
const LAND: (i32, i32) = (5_080, CLUSTER_Y);

/// Where a target is, which decides what reaches it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Place {
    /// On land, an aircraft that has landed included.
    Land,
    /// A hovercraft over the water.
    Hovering,
    /// A structure standing in the water.
    WaterStructure,
    Ship,
    /// A submarine on the surface.
    SurfacedSub,
    /// A submarine under the water.
    Sub,
    /// A seabed walker under the water.
    Seabed,
    Flying,
}

/// What a target is, the unit standing for it, how it is set up, and where.
type Target = (&'static str, &'static str, State, Place, (i32, i32));

/// Every kind of target.
const TARGETS: &[Target] = &[
    ("a tank", "t1_medium_tank", State::Still, Place::Land, LAND),
    ("a commander on land", "command_rig", State::Still, Place::Land, LAND),
    ("a structure", "power_generator", State::Still, Place::Land, (5_100, CLUSTER_Y)),
    ("a structure being built", "power_generator", State::Site, Place::Land, (5_100, CLUSTER_Y)),
    ("a wall", "wall", State::Still, Place::Land, (5_060, CLUSTER_Y)),
    ("a T4 on land", "rampart", State::Still, Place::Land, (5_150, CLUSTER_Y)),
    ("a landed plane", "t1_bomber", State::Still, Place::Land, LAND),
    ("an engineer over water", "t1_engineer", State::Still, Place::Hovering, WATER),
    ("a sonar", "t1_sonar", State::Still, Place::WaterStructure, WATER),
    ("a naval factory", "naval_factory", State::Still, Place::WaterStructure, (4_800, CLUSTER_Y)),
    ("a torpedo launcher", "t1_torpedo_launcher", State::Still, Place::WaterStructure, WATER),
    ("a naval factory being built", "naval_factory", State::Site, Place::WaterStructure, (4_800, CLUSTER_Y)),
    ("a frigate", "t1_frigate", State::Still, Place::Ship, WATER),
    ("a T4 ship", "dreadnought", State::Still, Place::Ship, (4_760, CLUSTER_Y)),
    ("a surfaced submarine", "t1_attack_sub", State::Surfaced, Place::SurfacedSub, WATER),
    ("a submarine", "t1_attack_sub", State::Still, Place::Sub, WATER),
    ("a commander on the seabed", "command_rig", State::Still, Place::Seabed, WATER),
    ("a field rig on the seabed", "field_rig", State::Still, Place::Seabed, WATER),
    ("a plane in flight", "t1_bomber", State::Flying, Place::Flying, LAND),
    ("a gunship in flight", "t2_gunship", State::Flying, Place::Flying, WATER),
    ("a T4 gunship in flight", "ecliptic", State::Flying, Place::Flying, WATER),
];

/// Why a weapon can never hit what is in this place, or `None` if it can: every "cannot attack" in
/// the game. A change here is a change of what a weapon is for, which is the design owner's.
fn cannot(weapon: &WeaponDef, place: Place) -> Option<&'static str> {
    use Place::*;
    match (weapon.targets, place) {
        (Targets::Ground, Flying) => Some("a gun, a bomb or a ground missile cannot follow an aircraft"),
        (Targets::Ground | Targets::Both, Sub | Seabed) => Some("only torpedoes go under the water"),
        (Targets::Air, Flying) | (Targets::Both, _) | (Targets::Ground, _) => None,
        (Targets::Air, _) => Some("anti-air bursts at aircraft in flight only"),
        (Targets::Naval | Targets::Submarines, Land | Flying) => Some("a torpedo runs in the water"),
        (Targets::Naval | Targets::Submarines, Hovering) => Some("a torpedo passes under a hovercraft"),
        (Targets::Naval | Targets::Submarines, WaterStructure) => Some("torpedoes hit ships and submarines, not what stands on the sea floor"),
        (Targets::Submarines, Ship | Seabed) => Some("a submarine hunter's torpedoes hit submarines only"),
        (Targets::Naval, Ship | SurfacedSub | Sub | Seabed) | (Targets::Submarines, SurfacedSub | Sub) => None,
    }
}

/// Units that refuse what their weapons are for, as they stand at the start of the test, each with why.
const EXCEPTIONS: &[(&str, &[Place], &str)] = &[
    ("t1_attack_sub", &[Place::Land, Place::Hovering, Place::WaterStructure], "its deck gun fires only on the surface, and surfacing is the player's to order (the design owner, 2026-12-31)"),
];

fn shooter_spot(def: &Blueprint) -> (i32, i32) {
    let weapon = def.weapon.unwrap();
    let range = weapon.range.to_num::<i32>();
    let least = weapon.min_range.to_num::<i32>();
    let distance = (range / 2).max(least + 150).min(range - 60);
    if def.is_air() {
        (6_500, CLUSTER_Y + 1_500)
    } else if matches!(def.movement, MoveClass::Naval | MoveClass::Submarine) || def.on_water {
        (4_700, CLUSTER_Y + distance.clamp(250, 7_300))
    } else {
        (5_140, CLUSTER_Y + distance)
    }
}

/// (the click's answer, whether the order hurt the target); `raw` skips the click.
fn attempt(terrain: &Terrain, reach: &ReachMap, faction: FactionId, shooter: BlueprintId, target: usize, raw: bool) -> (Option<PointerTarget>, bool) {
    let (_, key, state, _, at) = TARGETS[target];
    let mut world = world(terrain, faction);
    let victim_blueprint = world.blueprints.id(key);
    let victim = place(&mut world, victim_blueprint, Team::Red, at, state == State::Site);
    let entity = world.unit_entity(victim).unwrap();
    if let Ok(mut combat) = world.ecs.get::<&mut Combat>(entity) { combat.enabled = false; }
    {
        let mut health = world.ecs.get::<&mut Health>(entity).unwrap();
        health.max = fp_int(DUMMY_HEALTH);
        health.current = health.max;
    }
    if let Ok(mut flight) = world.ecs.get::<&mut Flight>(entity) { flight.max_fuel = 1_000_000; flight.fuel = 1_000_000; if state == State::Flying { flight.speed = Fp::ZERO; } }
    let mut commands = Vec::new();
    if state == State::Flying {
        world.ecs.get::<&mut UnitStats>(entity).unwrap().max_speed = Fp::ZERO;
        let here = point(at.0, at.1);
        commands.push(SimCommand::Patrol { units: vec![victim], points: vec![here, here + point(0, 50)], queued: false });
    }
    if state == State::Surfaced { commands.push(SimCommand::SetSurfaced { units: vec![victim], surfaced: true }); }
    world.advance_tick(&commands);
    for _ in 0..if key == "t1_bomber" || state == State::Surfaced { 200 } else { 2 } { world.advance_tick(&[]); }
    let airborne = world.ecs.get::<&Flight>(entity).is_ok_and(|flight| flight.airborne());
    assert_eq!(airborne, state == State::Flying, "{key} is in the air, or not, as it should be");
    let base = health(&world, victim);
    let def = world.blueprints.fielded(shooter.0, faction).clone();
    let id = place(&mut world, def.id, Team::Blue, shooter_spot(&def), false);
    let entity = world.unit_entity(id).unwrap();
    if let Ok(mut flight) = world.ecs.get::<&mut Flight>(entity) { flight.max_fuel = 1_000_000; flight.fuel = 1_000_000; }
    if let Ok(mut launcher) = world.ecs.get::<&mut Launcher>(entity) { launcher.stock = 5; }
    world.rebuild_grid();
    let snapshot = world.snapshot_for(Some(Team::Blue));
    let view = *snapshot.units.iter().find(|unit| unit.id == victim).unwrap();
    let to = |v: i32| f64::from(v) / 4096.0;
    let heights = HeightField::new(world.terrain.samples_per_side(), world.terrain.heights().to_vec(), 20.0, 1.0 / 16.0);
    let mut camera = Camera::new(f64::from(MAP), [1600.0, 1000.0]);
    camera.look_at(to(view.x), to(view.y), 400.0);
    let cursor = camera.world_to_screen([to(view.x), to(view.y), to(view.z)]).unwrap();
    let selected = [id];
    let click = RightClick {
        selected: &selected, units: &snapshot.units, wrecks: &snapshot.wrecks, blueprints: &world.blueprints, team: Team::Blue, camera: &camera, cursor,
        ground: camera.screen_to_ground(cursor, &heights), attack_move: false, contacts: &snapshot.contacts, footing: Footing::of(&snapshot), water: Some(0.0), reach: Some(reach),
    };
    let says = right_click_target(&click);
    let orders = if raw { vec![SimCommand::Attack { units: vec![id], target: victim }] } else { right_click_orders(&click) };
    if !raw && !orders.iter().any(|order| matches!(order, SimCommand::Attack { .. })) { return (says, false); }
    world.advance_tick(&orders);
    // Long enough for the slowest to come, and for artillery's wide scatter to find a small target.
    for _ in 0..1_500.max(30 * def.weapon.unwrap().reload_ticks) {
        world.advance_tick(&[]);
        if health(&world, victim) < base { return (says, true); }
    }
    (says, false)
}

fn health(world: &SimWorld, id: SimId) -> i32 { world.unit_health(id).map_or(0, |health| health.to_num::<i32>()) }

/// Every armed unit, by faction: the data's own, and a faction's copy where it fields one.
fn shooters(blueprints: &BlueprintDb) -> Vec<(BlueprintId, FactionId, String)> {
    let mut all = Vec::new();
    for (index, def) in blueprints.iter().enumerate() {
        let id = BlueprintId(index as u16);
        let mut seen = Vec::new();
        for faction in blueprints.factions().iter().filter(|faction| def.fielded_by(faction.id)) {
            let own = blueprints.fielded(id.0, faction.id);
            if own.weapon.is_some() && !seen.contains(&own.id) {
                seen.push(own.id);
                all.push((id, faction.id, format!("{} ({})", def.key, faction.key)));
            }
        }
    }
    all
}

#[test]
fn every_armed_unit_hurts_what_it_is_told_to_attack_or_refuses_for_a_written_reason() {
    let terrain = terrain();
    let reach = ReachMap::new(&terrain);
    let blueprints = BlueprintDb::standard();
    let shooters = shooters(&blueprints);
    let cases: Vec<(usize, usize)> = (0..shooters.len()).flat_map(|shooter| (0..TARGETS.len()).map(move |target| (shooter, target))).collect();
    assert!(cases.len() > 2_000, "only {} pairings", cases.len());
    let (next, failures) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    let threads = std::thread::available_parallelism().map_or(4, |count| count.get());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(&(shooter, target)) = cases.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let (id, faction, name) = &shooters[shooter];
                    let (what, _, _, place, _) = TARGETS[target];
                    let def = blueprints.fielded(id.0, *faction);
                    let weapons = || def.weapon.iter().chain(&def.extra_weapons);
                    let reason = weapons().map(|weapon| cannot(weapon, place)).reduce(|a, b| a.and(b)).flatten();
                    let (says, hurt) = attempt(&terrain, &reach, *faction, *id, target, false);
                    let taken = matches!(says, Some(PointerTarget::Attack | PointerTarget::Launch));
                    let excused = EXCEPTIONS.iter().any(|(key, places, _)| *key == def.key && places.contains(&place));
                    let wrong = match (reason, taken, hurt) {
                        (None, false, _) if excused => continue,
                        (None, true, _) if excused => "takes an order EXCEPTIONS says it refuses",
                        (None, true, true) => continue,
                        (None, true, _) => "takes the order, and never hurts it",
                        (None, false, _) => "refuses, though its weapons are for that",
                        (Some(_), true, _) => "takes the order, though `cannot` says its weapons are not for that",
                        // The order given past the click: what is refused must truly be impossible.
                        (Some(_), false, _) if attempt(&terrain, &reach, *faction, *id, target, true).1 => "refuses, yet the order would have hurt it",
                        (Some(_), false, _) => continue,
                    };
                    failures.lock().unwrap().push(format!("{name}, told to attack {what}: {wrong}"));
                }
            });
        }
    });
    let mut failures = failures.into_inner().unwrap();
    failures.sort();
    assert!(failures.is_empty(), "{} of {} pairings:\n{failures:#?}", failures.len(), cases.len());
}

/// A target known only by radar or sonar is attacked as if seen, so a click must take it for
/// the same kind of thing.
#[test]
fn a_contact_is_the_same_kind_of_target_as_the_unit_in_sight() {
    let terrain = terrain();
    for &(what, key, state, place, at) in TARGETS {
        let mut world = world(&terrain, FactionId::GARRISON);
        world.config.fog_of_war = true;
        let blueprint = world.blueprints.id(key);
        let target = self::place(&mut world, blueprint, Team::Red, at, state == State::Site);
        // Out of their sight, in their reach.
        for (sensor, spot) in [("deep_scan_array", (6_900, CLUSTER_Y)), ("t3_sonar", (3_300, CLUSTER_Y))] {
            let blueprint = world.blueprints.id(sensor);
            self::place(&mut world, blueprint, Team::Blue, spot, false);
        }
        let commands = match state {
            State::Flying => vec![SimCommand::Patrol { units: vec![target], points: vec![point(at.0, at.1), point(at.0, at.1 + 50)], queued: false }],
            State::Surfaced => vec![SimCommand::SetSurfaced { units: vec![target], surfaced: true }],
            State::Still | State::Site => Vec::new(),
        };
        world.advance_tick(&commands);
        for _ in 0..200 {
            world.advance_tick(&[]);
        }
        let fogged = world.snapshot_for(Some(Team::Blue));
        let plain = world.snapshot();
        let unit = plain.units.iter().find(|unit| unit.id == target).unwrap();
        let contact = fogged.contacts.iter().find(|contact| contact.unit == Some(target)).unwrap_or_else(|| panic!("{what} should be on radar or sonar"));
        assert_eq!(contact_target_kind(contact), unit_target_kind(unit, &world.blueprints, Footing::of(&plain)), "{what}, {place:?}");
    }
}
