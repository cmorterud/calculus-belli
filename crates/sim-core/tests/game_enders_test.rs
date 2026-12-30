//! T4 artillery (GAME_SPECIFICATION.md §14.3): the Bombard's shell that no shield stops, the
//! Isochrone's rings that land together, the Riveter's pairs that never stop, the power their guns
//! run on, and the word that goes to everyone when one is begun.

use sim_core::math::fp::{fp_int, Fp, Vec2Fp};
use sim_core::sim::blueprints::{Res, RING_TICKS};
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{Health, Projectile, Shield, SimId, Team};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::sim::world::SimWorld;

const PIECES: [&str; 3] = ["bombard", "isochrone", "riveter"];

fn world() -> SimWorld {
    let config = SimConfig { map_units: 10_240, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    for economy in &mut world.economies {
        for value in [&mut economy.base_mass_capacity, &mut economy.mass_capacity, &mut economy.mass, &mut economy.base_energy_capacity, &mut economy.energy_capacity, &mut economy.energy] {
            *value = Res::from_num(10_000_000);
        }
    }
    world
}

fn structure(world: &mut SimWorld, key: &str, team: Team, cell_x: u32, cell_y: u32) -> SimId {
    world.spawn_finished_structure(world.blueprints.id(key), team, cell_x, cell_y).expect("room")
}

/// The shells this unit has in the air.
fn shells(world: &SimWorld, source: SimId) -> usize {
    world.projectiles.iter().filter(|&&(_, entity)| world.ecs.get::<&Projectile>(entity).is_ok_and(|shell| shell.source == source)).count()
}

/// The ticks this unit fires on, with how many shells each time.
fn shots(world: &mut SimWorld, source: SimId, ticks: u32) -> Vec<(u32, usize)> {
    let mut seen = world.projectiles.last().map_or(0, |shell| shell.0 .0);
    let mut fired = Vec::new();
    for tick in 0..ticks {
        world.advance_tick(&[]);
        let newest = world.projectiles.iter().filter(|&&(id, entity)| id.0 > seen && world.ecs.get::<&Projectile>(entity).is_ok_and(|shell| shell.source == source)).map(|&(id, _)| id.0).collect::<Vec<_>>();
        if let Some(&last) = newest.last() {
            seen = last;
            fired.push((tick, newest.len()));
        }
    }
    fired
}

#[test]
fn no_shield_stops_the_bombard() {
    let mut stopped = Vec::new();
    for key in ["bombard", "t3_artillery"] {
        let mut world = world();
        let gun = structure(&mut world, key, Team::Blue, 20, 200);
        let shield = structure(&mut world, "t3_heavy_shield", Team::Red, 300, 200);
        // Out of the blast, but under the dome.
        world.ecs.get::<&mut Health>(world.unit_entity(shield).unwrap()).unwrap().max = fp_int(300_000);
        world.ecs.get::<&mut Health>(world.unit_entity(shield).unwrap()).unwrap().current = fp_int(300_000);
        let full = world.ecs.get::<&Shield>(world.unit_entity(shield).unwrap()).unwrap().health;
        assert!((0..400).any(|_| { world.advance_tick(&[]); shells(&world, gun) > 0 }), "{key} fires");
        while shells(&world, gun) > 0 {
            world.advance_tick(&[]);
        }
        let dome = world.ecs.get::<&Shield>(world.unit_entity(shield).unwrap()).unwrap().health;
        let hurt = world.unit_health(shield).unwrap() < fp_int(300_000);
        stopped.push((dome < full, hurt));
    }
    assert_eq!(stopped, [(false, true), (true, false)], "the dome, then the generator under it: hurt by the Bombard's shell, and by the installation's");
}

#[test]
fn the_isochrones_rings_land_together_and_close_in() {
    let mut world = world();
    let gun = structure(&mut world, "isochrone", Team::Blue, 20, 200);
    let target = structure(&mut world, "mass_storage", Team::Red, 300, 200);
    let aim = world.unit_position(target).unwrap().xy();
    let rings: Vec<_> = world.blueprints.get(world.blueprints.id("isochrone")).weapon.unwrap().rings.iter().collect();
    assert!((0..400).any(|_| { world.advance_tick(&[]); shells(&world, gun) > 0 }));
    assert_eq!(shells(&world, gun) as u32, rings.iter().map(|ring| ring.shells).sum::<u32>(), "every shell at once");
    // Where each comes down, and when.
    let mut landed: Vec<(u32, f64)> = Vec::new();
    let mut last: std::collections::BTreeMap<SimId, Vec2Fp> = Default::default();
    for tick in 0..1_000 {
        let now: std::collections::BTreeMap<SimId, Vec2Fp> = world.projectiles.iter().map(|&(id, entity)| (id, world.ecs.get::<&sim_core::sim::components::Position>(entity).unwrap().0.xy() + world.ecs.get::<&Projectile>(entity).unwrap().velocity.xy())).collect();
        for (id, at) in &last {
            if !now.contains_key(id) {
                landed.push((tick, (at.x - aim.x).to_num::<f64>().hypot((at.y - aim.y).to_num::<f64>())));
            }
        }
        if now.is_empty() {
            break;
        }
        last = now;
        world.advance_tick(&[]);
    }
    let mut from = 0;
    let mut before = None;
    for ring in rings {
        let ring_landed = &landed[from..from + ring.shells as usize];
        from += ring.shells as usize;
        let tick = ring_landed[0].0;
        assert!(ring_landed.iter().all(|shell| shell.0 == tick), "a ring lands at one instant: {ring_landed:?}");
        assert!(ring_landed.iter().all(|shell| (shell.1 - ring.radius.to_num::<f64>()).abs() < 25.0), "{} from the aim: {ring_landed:?}", ring.radius);
        assert!(before.is_none_or(|before| tick == before + RING_TICKS), "and the next {RING_TICKS} ticks later");
        before = Some(tick);
    }
    assert!(world.unit_health(target).is_none(), "the last ring takes what it closed on");
}

#[test]
fn the_riveter_fires_pairs_and_never_stops() {
    let mut world = world();
    let gun = structure(&mut world, "riveter", Team::Blue, 20, 200);
    let target = structure(&mut world, "wall", Team::Red, 300, 200);
    world.ecs.get::<&mut Health>(world.unit_entity(target).unwrap()).unwrap().max = fp_int(500_000);
    world.ecs.get::<&mut Health>(world.unit_entity(target).unwrap()).unwrap().current = fp_int(500_000);
    let fired = shots(&mut world, gun, 1_000);
    let first = fired[0].0;
    let wanted: Vec<(u32, usize)> = (0..).flat_map(|pair| [(first + pair * 40, 1), (first + pair * 40 + 1, 1)]).take_while(|shot| shot.0 < 1_000).collect();
    assert_eq!(fired, wanted);
}

/// The gun loads while its power is paid for, and no longer: with the energy gone, or paused, it
/// stops where it was, and goes on from there.
#[test]
fn a_gun_loads_only_while_it_is_powered() {
    for key in PIECES {
        let mut world = world();
        let gun = structure(&mut world, key, Team::Blue, 20, 200);
        let target = structure(&mut world, "wall", Team::Red, 300, 200);
        world.ecs.get::<&mut Health>(world.unit_entity(target).unwrap()).unwrap().max = fp_int(500_000);
        world.ecs.get::<&mut Health>(world.unit_entity(target).unwrap()).unwrap().current = fp_int(500_000);
        assert!(!shots(&mut world, gun, 400).is_empty(), "{key} fires");
        let before = world.economies[0].energy;
        world.advance_tick(&[]);
        let upkeep = world.blueprints.get(world.blueprints.id(key)).upkeep;
        assert_eq!(before - world.economies[0].energy, upkeep, "{key} draws its power whether it fires or loads");
        world.economies[0].energy = Res::ZERO;
        world.advance_tick(&[]);
        assert_eq!(shots(&mut world, gun, 1_500), [], "{key} without power");
        world.economies[0].energy = Res::from_num(10_000_000);
        assert!(!shots(&mut world, gun, 700).is_empty(), "{key} powered again");
        world.advance_tick(&[SimCommand::SetPaused { units: vec![gun], paused: true }]);
        world.advance_tick(&[]);
        let paused = world.economies[0].energy;
        assert_eq!(shots(&mut world, gun, 700), [], "{key} paused");
        assert_eq!(world.economies[0].energy, paused, "a paused {key} costs nothing");
    }
}

/// Everyone is told when one is begun and when it is finished, seen or not.
#[test]
fn everyone_is_told_of_one() {
    let config = SimConfig { map_units: 10_240, terrain: TerrainStyle::Flat, fog_of_war: true, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    for economy in &mut world.economies {
        for value in [&mut economy.base_mass_capacity, &mut economy.mass_capacity, &mut economy.mass, &mut economy.base_energy_capacity, &mut economy.energy_capacity, &mut economy.energy] {
            *value = Res::from_num(10_000_000);
        }
    }
    let ender = world.blueprints.id("bombard");
    let at = Vec2Fp::new(fp_int(1_000), fp_int(1_000));
    let engineer = world.spawn_mobile(world.blueprints.id("t3_engineer"), Team::Blue, at);
    let mut told = Vec::new();
    world.advance_tick(&[SimCommand::Build { units: vec![engineer], blueprint: ender, cell_x: 60, cell_y: 60, queued: false }]);
    for _ in 0..400 {
        told.extend(world.snapshot_for(Some(Team::Red)).game_enders.iter().map(|news| (news.team, news.blueprint, news.finished)));
        if let Some(site) = world.structures.first().copied() {
            if let Ok(mut site) = world.ecs.get::<&mut sim_core::sim::components::Construction>(site.1) {
                site.progress = site.progress.max(Res::ONE - Res::from_bits(1));
            }
        }
        world.advance_tick(&[]);
    }
    assert_eq!(told, [(Team::Blue, ender.0, false), (Team::Blue, ender.0, true)]);
    let site = world.structures.first().expect("the Bombard").0;
    let health = world.unit_health(site).unwrap();
    assert!(health > Fp::ZERO && health < fp_int(49_400), "it started as every site does, at a share of its health: {health}");
}
