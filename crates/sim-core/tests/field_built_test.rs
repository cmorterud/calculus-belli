//! T4 units are too big for a factory, so builders raise them in the field (the design owner's
//! pick, 2026-12-22, `Blueprint::field_built`): the unit's site stands on a footprint of cells
//! as a structure's does, held still and unarmed, and the finished unit walks off.

use sim_core::math::fp::{fp_int, Fp, Vec2Fp};
use sim_core::sim::blueprints::Res;
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{Construction, Footprint, SimId, Team, UnitStats};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::sim::terrain::{Terrain, HEIGHT_FRAC_BITS};
use sim_core::sim::world::SimWorld;

const MAP: i32 = 10_240;

/// Flat land, with more materiel and energy than anything costs.
fn world() -> SimWorld {
    let cells = (MAP / 20) as usize;
    let samples = cells + 1;
    let heights: Vec<i16> = vec![(20 << HEIGHT_FRAC_BITS) as i16; samples * samples];
    let terrain = Terrain::from_heights(MAP, heights, &vec![false; cells * cells], Fp::ZERO);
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

fn field_built_key(world: &SimWorld) -> String {
    world.blueprints.iter().find(|unit| unit.field_built).map(|unit| unit.key.clone()).expect("a field-built unit in the data")
}

#[test]
fn t3_engineers_raise_a_t4_unit_in_the_field_and_it_walks_off_finished() {
    let mut world = world();
    let key = field_built_key(&world);
    let blueprint = world.blueprints.id(&key);
    let def = world.blueprints.get(blueprint).clone();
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
        let found = world.units.iter().find(|(_, entity)| world.ecs.get::<&sim_core::sim::components::Blueprinted>(*entity).is_ok_and(|unit| unit.0 == blueprint)).copied();
        if let Some((id, entity)) = found {
            site = Some(id);
            let at = world.unit_position(id).expect("standing").xy();
            if world.ecs.get::<&Construction>(entity).is_ok() {
                // Under construction: it holds its ground, and keeps its cells from others.
                assert!(world.ecs.get::<&Footprint>(entity).is_ok(), "its site has a footprint");
                assert!(!world.terrain.cell_is_open(cell_x + 1, cell_y + 1), "its site's ground is taken");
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
    assert!(world.terrain.cell_is_open(cell_x + 1, cell_y + 1), "its ground is open again");

    // Finished, it walks off.
    let from = world.unit_position(id).expect("standing").xy();
    world.advance_tick(&[SimCommand::Move { units: vec![id], goal: from + Vec2Fp::new(fp_int(1_200), Fp::ZERO) }]);
    for _ in 0..300 {
        world.advance_tick(&[]);
    }
    let to = world.unit_position(id).expect("standing").xy();
    assert!(to.x - from.x > fp_int(300), "it walked off: from {from:?} to {to:?}");
}
