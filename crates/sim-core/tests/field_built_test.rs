//! T4 units are too big for a factory, so builders raise them in the field (the design owner's
//! pick, 2026-12-22, `Blueprint::field_built`): the unit's site stands on a footprint of cells
//! as a structure's does, held still and unarmed, and the finished unit walks off.

use sim_core::math::fp::{fp_int, Fp, Vec2Fp};
use sim_core::sim::blueprints::Res;
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{Construction, Flight, Footprint, Health, SimId, Team, UnitStats};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::sim::terrain::{Terrain, HEIGHT_FRAC_BITS};
use sim_core::sim::world::SimWorld;

const MAP: i32 = 10_240;

/// Flat land, or with `sea` deep water over all of it, with more materiel and energy than
/// anything costs.
fn world_of(sea: bool) -> SimWorld {
    let cells = (MAP / 20) as usize;
    let samples = cells + 1;
    let heights: Vec<i16> = vec![(20 << HEIGHT_FRAC_BITS) as i16; samples * samples];
    let water = if sea { fp_int(120) } else { Fp::ZERO };
    let terrain = Terrain::from_heights(MAP, heights, &vec![false; cells * cells], water);
    let config = SimConfig { map_units: MAP, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let mut world = SimWorld::with_terrain(config, 1, terrain);
    world.prepare_map();
    for economy in &mut world.economies {
        for value in [&mut economy.base_mass_capacity, &mut economy.mass_capacity, &mut economy.base_energy_capacity, &mut economy.energy_capacity] {
            *value = Res::from_num(100_000_000);
        }
        economy.mass = Res::from_num(50_000_000);
        economy.energy = Res::from_num(50_000_000);
    }
    world
}

#[test]
fn t3_engineers_raise_a_t4_unit_in_the_field_and_it_walks_off_finished() {
    raise_and_move_off(world_of(false), "rampart", |world, x, y| world.terrain.cell_is_open(x, y));
}

/// A T4 bomber is raised on the ground, and takes off from where it stood.
#[test]
fn t3_engineers_raise_a_t4_bomber_and_it_flies_off_finished() {
    // The Directorate's: only its builders raise it.
    let mut world = world_of(false);
    let directorate = world.blueprints.find_faction("directorate").expect("the Directorate");
    world.set_faction(sim_core::sim::components::PlayerId(0), directorate);
    raise_and_move_off(world, "ecliptic", |world, x, y| world.terrain.cell_is_open(x, y));
}

/// A T4 bomber's site stands on the ground (the design owner, 2027-01-02: it was raised at the height
/// it flies at), where guns that hit ground units hit it and anti-air leaves it alone.
#[test]
fn a_t4_bomber_is_raised_on_the_ground_and_hit_as_ground_units_are() {
    let lost_to = |attacker: &str| {
        let mut world = world_of(false);
        let blueprint = world.blueprints.id("ecliptic");
        let directorate = world.blueprints.find_faction("directorate").expect("the Directorate");
        world.set_faction(sim_core::sim::components::PlayerId(0), directorate);
        let engineer = world.blueprints.id("t3_engineer");
        let engineers: Vec<SimId> = (0..3).map(|index| world.spawn_mobile(engineer, Team::Blue, Vec2Fp::new(fp_int(3_900 + 40 * index), fp_int(3_960)))).collect();
        world.advance_tick(&[SimCommand::Build { units: engineers.clone(), blueprint, cell_x: 200, cell_y: 200, queued: false }]);
        for _ in 0..200 {
            world.advance_tick(&[]);
        }
        world.advance_tick(&[SimCommand::Stop { units: engineers }]);
        let (id, entity) = world.units.iter().find(|(_, entity)| world.ecs.get::<&Flight>(*entity).is_ok()).copied().expect("a site was started");
        assert!(world.ecs.get::<&Construction>(entity).is_ok(), "still going up");
        let at = world.unit_position(id).expect("standing");
        assert_rests(&world, id, entity);
        // It keeps the ground under its wings clear.
        assert!(world.is_built_on(200, 200) && world.is_built_on(210, 210), "its site is as wide as it is drawn");
        assert!(!world.can_place(world.blueprints.id("power_generator"), 210, 205), "nothing is built under its wings");
        let health = |world: &SimWorld| world.ecs.get::<&Health>(entity).map_or(Fp::ZERO, |health| health.current);
        let before = health(&world);
        let attacker = world.blueprints.id(attacker);
        for index in 0..4 {
            world.spawn_mobile(attacker, Team::Red, at.xy() + Vec2Fp::new(fp_int(160), fp_int(30 * index)));
        }
        for _ in 0..60 {
            world.advance_tick(&[]);
        }
        before - health(&world)
    };
    assert!(lost_to("t1_medium_tank") > Fp::ZERO, "tanks hit it");
    assert_eq!(lost_to("t1_mobile_aa"), Fp::ZERO, "anti-air leaves it alone");
}

/// Finished, it stays down where it was raised until it is sent off, and then climbs to its height.
#[test]
fn a_finished_t4_bomber_rests_where_it_was_raised_and_takes_off_once_sent() {
    let mut world = world_of(false);
    let id = world.spawn_finished_structure(world.blueprints.id("ecliptic"), Team::Blue, 200, 200).expect("it fits");
    let entity = world.unit_entity(id).expect("just made");
    let at = world.unit_position(id).expect("standing");
    for _ in 0..60 {
        world.advance_tick(&[]);
        assert_rests(&world, id, entity);
    }
    assert_eq!(world.unit_position(id), Some(at), "it stays where it was raised");
    world.advance_tick(&[SimCommand::Move { units: vec![id], goal: at.xy() + Vec2Fp::new(fp_int(3_000), Fp::ZERO) }]);
    for _ in 0..60 {
        world.advance_tick(&[]);
    }
    let flight = *world.ecs.get::<&Flight>(entity).expect("it flies");
    assert_eq!(flight.altitude, flight.elevation, "sent off, it climbs to its height");
}

fn assert_rests(world: &SimWorld, id: SimId, entity: hecs::Entity) {
    let at = world.unit_position(id).expect("standing");
    let radius = world.ecs.get::<&UnitStats>(entity).expect("stats").radius;
    assert_eq!(at.z, world.terrain.height_at(at.xy()) + radius, "it rests on the ground");
    assert!(!world.ecs.get::<&Flight>(entity).expect("it flies").airborne(), "it is landed");
}

/// A T4 ship is raised on the water it will sail, by hovering T3 engineers.
#[test]
fn t3_engineers_raise_a_t4_ship_on_the_water_and_it_sails_off_finished() {
    raise_and_move_off(world_of(true), "dreadnought", |world, x, y| world.terrain.cell_is_navigable(x, y));
}

fn raise_and_move_off(mut world: SimWorld, key: &str, open: impl Fn(&SimWorld, u32, u32) -> bool) {
    let blueprint = world.blueprints.id(key);
    let def = world.blueprints.get(blueprint).clone();
    assert!(def.field_built, "{key} is raised in the field");
    assert!(!def.is_structure() && def.is_placed() && def.speed > Fp::ZERO, "{key} is a mobile unit placed in the field");
    assert!(i32::from(def.footprint) * 20 >= def.radius.to_num::<i32>() * 2, "its site covers its width");
    let engineer = world.blueprints.id("t3_engineer");
    assert!(world.blueprints.get(engineer).builds.contains(&blueprint), "T3 engineers build {key}");
    let engineers: Vec<SimId> = (0..12).map(|index| world.spawn_mobile(engineer, Team::Blue, Vec2Fp::new(fp_int(3_600 + 40 * index), fp_int(3_400)))).collect();
    let (cell_x, cell_y) = (200, 200);
    world.advance_tick(&[SimCommand::Build { units: engineers.clone(), blueprint, cell_x, cell_y, queued: false }]);

    let mut site = None;
    let mut started_at = None;
    for _ in 0..40_000 {
        world.advance_tick(&[]);
        let found = world.units.iter().find(|(_, entity)| world.ecs.get::<&sim_core::sim::components::Blueprinted>(*entity).is_ok_and(|unit| world.blueprints.base(unit.0) == blueprint)).copied();
        if let Some((id, entity)) = found {
            site = Some(id);
            let at = world.unit_position(id).expect("standing").xy();
            if world.ecs.get::<&Construction>(entity).is_ok() {
                // Under construction: it holds its ground, and keeps its cells from others.
                assert!(world.ecs.get::<&Footprint>(entity).is_ok(), "its site has a footprint");
                assert!(!open(&world, cell_x + 1, cell_y + 1), "its site's ground is taken");
                assert!(!world.ecs.get::<&UnitStats>(entity).expect("stats").is_structure, "it is a unit, not a structure");
                assert_eq!(*started_at.get_or_insert(at), at, "it does not move while it is raised");
            } else {
                break;
            }
        }
    }
    let id = site.expect("a site was started");
    let entity = world.unit_entity(id).expect("it was finished, not lost");
    assert!(world.ecs.get::<&Construction>(entity).is_err(), "it was finished");
    assert!(world.ecs.get::<&Footprint>(entity).is_err(), "its footprint is gone");
    assert!(open(&world, cell_x + 1, cell_y + 1), "its ground is open again");

    if world.ecs.get::<&Flight>(entity).is_ok() {
        assert_rests(&world, id, entity);
    }

    // Finished, it walks off.
    let from = world.unit_position(id).expect("standing").xy();
    world.advance_tick(&[SimCommand::Move { units: vec![id], goal: from + Vec2Fp::new(fp_int(1_200), Fp::ZERO) }]);
    for _ in 0..300 {
        world.advance_tick(&[]);
    }
    let to = world.unit_position(id).expect("standing").xy();
    assert!(to.x - from.x > fp_int(300), "it walked off: from {from:?} to {to:?}");
}

/// A stun on a field site wears off after the unit is finished (2026-12-27): finishing let the unit
/// go from the list that wears stuns down, and it kept the stun for the rest of the match.
#[test]
fn a_stun_on_a_field_site_wears_off_once_the_unit_is_finished() {
    let mut world = world_of(false);
    let blueprint = world.blueprints.id("rampart");
    let engineers: Vec<SimId> = (0..12).map(|index| world.spawn_mobile(world.blueprints.id("t3_engineer"), Team::Blue, Vec2Fp::new(fp_int(3_600 + 40 * index), fp_int(3_400)))).collect();
    for &id in &engineers {
        world.ecs.get::<&mut sim_core::sim::components::Builder>(world.unit_entity(id).unwrap()).unwrap().power = fp_int(2_000);
    }
    world.advance_tick(&[SimCommand::Build { units: engineers.clone(), blueprint, cell_x: 200, cell_y: 200, queued: false }]);
    let site_of = |world: &SimWorld| world.units.iter().find(|(_, entity)| world.ecs.get::<&sim_core::sim::components::Blueprinted>(*entity).is_ok_and(|unit| unit.0 == blueprint)).map(|&(_, entity)| entity);
    let mut stunned = None;
    for _ in 0..4_000 {
        world.advance_tick(&[]);
        let Some(site) = site_of(&world) else { continue };
        let building = world.ecs.get::<&Construction>(site).is_ok();
        if building && stunned.is_none() {
            world.ecs.insert_one(site, sim_core::sim::components::Stunned { ticks_left: 2_000 }).unwrap();
            stunned = Some(site);
        } else if !building {
            break;
        }
    }
    let unit = stunned.expect("it was stunned while it went up");
    assert!(world.ecs.get::<&Construction>(unit).is_err(), "finished");
    assert!(world.ecs.get::<&sim_core::sim::components::Stunned>(unit).is_ok(), "still stunned");
    for _ in 0..2_000 {
        world.advance_tick(&[]);
    }
    assert!(world.ecs.get::<&sim_core::sim::components::Stunned>(unit).is_err(), "worn off");
}

/// Every engineer told to raise a T4 unit works on it, whatever the faction (2026-12-27): the site
/// is the faction's own copy of the unit, which all but the first took for something else in the
/// way.
#[test]
fn a_group_told_to_raise_a_t4_unit_all_work_on_it_in_every_faction() {
    for faction in ["garrison", "breakers", "directorate"] {
        let mut world = world_of(false);
        world.set_faction(sim_core::sim::components::PlayerId(0), world.blueprints.find_faction(faction).expect("a faction"));
        let engineer = world.blueprints.id("t3_engineer");
        let giant = world.blueprints.builds_for(engineer, world.faction_of(sim_core::sim::components::PlayerId(0))).find(|&made| {
            let unit = world.blueprints.get(made);
            unit.field_built && !unit.on_water && unit.takes_tempo()
        });
        let giant = giant.expect("a T4 unit raised on land");
        let engineers: Vec<SimId> = (0..6).map(|index| world.spawn_mobile(engineer, Team::Blue, Vec2Fp::new(fp_int(3_900 + 40 * index), fp_int(3_960)))).collect();
        world.advance_tick(&[SimCommand::Build { units: engineers.clone(), blueprint: giant, cell_x: 200, cell_y: 200, queued: false }]);
        for _ in 0..300 {
            world.advance_tick(&[]);
        }
        let working = engineers.iter().filter(|&&id| !world.ecs.get::<&sim_core::sim::components::Builder>(world.unit_entity(id).unwrap()).unwrap().tasks.is_empty()).count();
        assert_eq!(working, engineers.len(), "{faction}: working on it");
    }
}

/// A T4 unit is not raised where it could never leave (2026-12-31): each was made a third wider, and
/// in a clearing with a narrow way out one stood where it was finished for the whole match.
#[test]
fn a_t4_unit_is_not_raised_in_a_clearing_it_is_too_wide_to_leave() {
    let cells = (MAP / 20) as usize;
    // Cliffs 30 cells wide round a clearing of 14 cells, with a way out to the east.
    let world = |way_out: usize| {
        let blocked: Vec<bool> = (0..cells * cells)
            .map(|cell| {
                let (x, y) = (cell % cells, cell / cells);
                let cliffs = (170..244).contains(&x) && (170..244).contains(&y);
                let clearing = (200..214).contains(&x) && (200..214).contains(&y);
                let way = x >= 214 && (200..200 + way_out).contains(&y);
                cliffs && !clearing && !way
            })
            .collect();
        let heights = vec![(20 << HEIGHT_FRAC_BITS) as i16; (cells + 1) * (cells + 1)];
        let terrain = Terrain::from_heights(MAP, heights, &blocked, Fp::ZERO);
        let config = SimConfig { map_units: MAP, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
        SimWorld::with_terrain(config, 1, terrain)
    };
    for key in ["rampart", "drophammer", "cleaver", "courser", "isobath"] {
        let (narrow, wide) = (world(6), world(9));
        let blueprint = narrow.blueprints.id(key);
        assert!(!narrow.can_place(blueprint, 202, 202), "{key} could not get out");
        assert!(wide.can_place(blueprint, 202, 202), "{key} could");
        assert!(narrow.can_place(blueprint, 100, 100), "{key} on open ground");
        assert!(narrow.can_place(narrow.blueprints.id("land_factory_t1"), 202, 202), "its tanks get out");
    }

    // What the rule lets through does get out.
    let mut world = world(9);
    let blueprint = world.blueprints.id("drophammer");
    let id = world.spawn_finished_structure(blueprint, Team::Blue, 202, 202).expect("it fits");
    world.advance_tick(&[SimCommand::Move { units: vec![id], goal: Vec2Fp::new(fp_int(5_400), fp_int(4_100)) }]);
    for _ in 0..600 {
        world.advance_tick(&[]);
    }
    assert!(world.unit_position(id).expect("standing").x > fp_int(244 * 20), "it got out: {:?}", world.unit_position(id));
}
