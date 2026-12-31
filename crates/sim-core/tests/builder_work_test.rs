//! Builders' other work against the unit data (GAME_SPECIFICATION.md §6, §5): every builder that
//! walks captures an enemy in half the enemy's build time at its build power, for the enemy's
//! energy, and reclaims at 2 materiel and 10 energy a second for each point of build power.

use sim_core::math::fp::{fp_int, Fp, Vec2Fp};
use sim_core::sim::blueprints::{Blueprint, Res};
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{BuildTask, Builder, Health, SimId, Team, UnitStats, Wreck, WreckKind};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::sim::world::SimWorld;

fn world() -> SimWorld {
    let config = SimConfig { map_units: 10_240, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    for economy in &mut world.economies {
        for value in [&mut economy.base_mass_capacity, &mut economy.mass_capacity, &mut economy.base_energy_capacity, &mut economy.energy_capacity] {
            *value = Res::from_num(10_000_000);
        }
        economy.mass = Res::from_num(1_000_000);
        economy.energy = Res::from_num(1_000_000);
    }
    world
}

/// The builders that walk, other than ships, which cannot reach a unit on land.
fn walking_builders() -> Vec<Blueprint> {
    world()
        .blueprints
        .iter()
        .filter(|def| !def.is_structure() && !def.is_air() && def.build_power > Fp::ZERO && def.speed > Fp::ZERO)
        .filter(|def| !matches!(def.movement, sim_core::sim::components::MoveClass::Naval | sim_core::sim::components::MoveClass::Submarine))
        .cloned()
        .collect()
}

#[test]
fn every_builder_captures_in_half_the_build_time_for_the_energy() {
    let mut failures = Vec::new();
    let builders = walking_builders();
    assert!(builders.len() >= 5, "only {} builders", builders.len());
    for def in builders {
        // The same, with and without the capture, so that the builder's own income and upkeep
        // are left out of what the capture cost.
        let setup = || {
            let mut world = world();
            let builder = world.spawn_mobile(world.blueprints.id(&def.key), Team::Blue, Vec2Fp::new(fp_int(3_000), fp_int(3_000)));
            // Close beside it, unable to shoot or move.
            let target = world.spawn_mobile(world.blueprints.id("t1_medium_tank"), Team::Red, Vec2Fp::new(fp_int(3_040), fp_int(3_000)));
            world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(target).unwrap()).unwrap().enabled = false;
            world.ecs.get::<&mut UnitStats>(world.unit_entity(target).unwrap()).unwrap().max_speed = Fp::ZERO;
            world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(builder).unwrap()).unwrap().enabled = false;
            (world, builder, target)
        };
        let (mut world, builder, target) = setup();
        let (mut control, _, _) = setup();
        let target_def = world.blueprints.get(world.blueprints.id("t1_medium_tank")).clone();
        let (power, arm_ticks) = {
            let held = world.ecs.get::<&Builder>(world.unit_entity(builder).unwrap()).unwrap();
            (held.power, held.arm_ticks)
        };
        world.advance_tick(&[SimCommand::Capture { units: vec![builder], target }]);
        control.advance_tick(&[]);
        // An engineer reaches its arms out first, and only then starts.
        let expected = target_def.build_time.to_num::<f64>() * 10.0 / 2.0 / power.to_num::<f64>() + f64::from(arm_ticks);
        let taken = (0..(expected as u32 * 2 + 100)).find(|_| {
            world.advance_tick(&[]);
            control.advance_tick(&[]);
            world.ecs.get::<&UnitStats>(world.unit_entity(target).unwrap()).unwrap().team == Team::Blue
        });
        let spent = control.economies[0].energy - world.economies[0].energy;
        match taken {
            None => failures.push(format!("{}: never captured it", def.key)),
            Some(ticks) if (f64::from(ticks + 1) - expected).abs() > expected * 0.02 + 3.0 => {
                failures.push(format!("{}: captured in {} ticks, expected {expected:.0}", def.key, ticks + 1));
            }
            _ if (spent - target_def.energy).abs() > target_def.energy / 100 + Res::from_num(1) => {
                failures.push(format!("{}: spent {spent} energy, expected {}", def.key, target_def.energy));
            }
            _ => {}
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn every_builder_reclaims_at_its_build_powers_rate() {
    let mut failures = Vec::new();
    for def in walking_builders() {
        let mut world = world();
        let builder = world.spawn_mobile(world.blueprints.id(&def.key), Team::Blue, Vec2Fp::new(fp_int(3_000), fp_int(3_000)));
        let power = world.ecs.get::<&Builder>(world.unit_entity(builder).unwrap()).unwrap().power;
        // A tree beside it, for energy, and a big rock, for materiel.
        for (kind, radius) in [(WreckKind::Tree, Fp::ZERO), (WreckKind::Rock, fp_int(10))] {
            let wreck = world.spawn_scenery(kind, Vec2Fp::new(fp_int(3_030), fp_int(3_000)), radius);
            // A great deal in it, so that it lasts.
            let index = world.wrecks.binary_search_by_key(&wreck, |wreck| wreck.0).unwrap();
            let entity = world.wrecks[index].1;
            {
                let mut held = world.ecs.get::<&mut Wreck>(entity).unwrap();
                held.mass = Res::from_num(100_000);
                held.energy = Res::from_num(100_000);
            }
            world.advance_tick(&[SimCommand::Reclaim { units: vec![builder], target: wreck }]);
            for _ in 0..30 {
                world.advance_tick(&[]);
            }
            let before = *world.ecs.get::<&Wreck>(entity).unwrap();
            let ticks = 50;
            for _ in 0..ticks {
                world.advance_tick(&[]);
            }
            let after = *world.ecs.get::<&Wreck>(entity).unwrap();
            let per_second = |gone: Res| (gone / i64::from(ticks) * 10).to_num::<f64>();
            let (mass, energy) = (per_second(before.mass - after.mass), per_second(before.energy - after.energy));
            let (want_mass, want_energy) = (power.to_num::<f64>() * 2.0, power.to_num::<f64>() * 10.0);
            if (mass - want_mass).abs() > want_mass * 0.01 + 0.01 || (energy - want_energy).abs() > want_energy * 0.01 + 0.01 {
                failures.push(format!("{} reclaiming a {kind:?}: {mass:.2} materiel and {energy:.2} energy a second, expected {want_mass:.2} and {want_energy:.2}", def.key));
            }
            world.advance_tick(&[SimCommand::Stop { units: vec![builder] }]);
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Every builder repairs at its build power's rate: what it restores a tick is the same share of
/// the unit's full health as its build power is of the unit's build time, so a full repair takes
/// as long as building it.
#[test]
fn every_builder_repairs_at_its_build_powers_rate() {
    use sim_core::sim::components::Health;
    let mut failures = Vec::new();
    for def in walking_builders() {
        let mut world = world();
        let builder = world.spawn_mobile(world.blueprints.id(&def.key), Team::Blue, Vec2Fp::new(fp_int(3_000), fp_int(3_000)));
        let patient_def = world.blueprints.get(world.blueprints.id("t2_heavy_tank")).clone();
        let patient = world.spawn_mobile(world.blueprints.id("t2_heavy_tank"), Team::Blue, Vec2Fp::new(fp_int(3_040), fp_int(3_000)));
        let entity = world.unit_entity(patient).unwrap();
        world.ecs.get::<&mut UnitStats>(entity).unwrap().max_speed = Fp::ZERO;
        {
            let mut health = world.ecs.get::<&mut Health>(entity).unwrap();
            health.current = health.max / 10;
        }
        let power = world.ecs.get::<&Builder>(world.unit_entity(builder).unwrap()).unwrap().power;
        world.advance_tick(&[SimCommand::Repair { units: vec![builder], target: patient }]);
        for _ in 0..20 {
            world.advance_tick(&[]);
        }
        let before = world.unit_health(patient).unwrap();
        let ticks = 30;
        for _ in 0..ticks {
            world.advance_tick(&[]);
        }
        let gained = (world.unit_health(patient).unwrap() - before).to_num::<f64>() / f64::from(ticks);
        let expected = patient_def.health.to_num::<f64>() * power.to_num::<f64>() / (patient_def.build_time.to_num::<f64>() * 10.0);
        if (gained - expected).abs() > expected * 0.01 + 0.01 {
            failures.push(format!("{}: repaired {gained:.2} a tick, expected {expected:.2}", def.key));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// An engineer whose place round a structure is taken by the time it gets there works from beside
/// it. It once walked on the spot there for as long as its walk across the map would have taken,
/// and then set out for the same place again (2026-12-29).
#[test]
fn an_engineer_whose_place_is_taken_works_from_beside_it() {
    let mut world = world();
    let engineer = world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, Vec2Fp::new(fp_int(1_000), fp_int(6_000)));
    let factory = world.spawn_finished_structure(world.blueprints.id("land_factory_t1"), Team::Blue, 160, 310).unwrap();
    let factory = world.unit_entity(factory).map(|entity| (factory, entity)).unwrap();
    let hurt = {
        let mut health = world.ecs.get::<&mut Health>(factory.1).unwrap();
        health.current /= 2;
        health.current
    };
    world.advance_tick(&[SimCommand::Repair { units: vec![engineer], target: factory.0 }]);
    let entity = world.unit_entity(engineer).unwrap();
    let (mut post, mut ticks) = (None, 0);
    while post.is_none() && ticks < 100 {
        world.advance_tick(&[]);
        post = world.ecs.get::<&Builder>(entity).unwrap().post;
        ticks += 1;
    }
    let (_, post) = post.expect("it has a place to go to");
    // Another factory goes up there while it is on its way.
    let second = world.spawn_finished_structure(world.blueprints.id("land_factory_t1"), Team::Blue, 156, 310).expect("room for it");
    assert!((world.unit_position(second).unwrap().x - post.x).abs() < fp_int(20) && post.y == world.unit_position(second).unwrap().y, "it stands on the place: {post:?}");
    let speed = world.ecs.get::<&UnitStats>(entity).unwrap().max_speed;
    let walk = (fp_int(2_400) / speed).to_num::<u32>();
    for _ in 0..walk + 200 {
        world.advance_tick(&[]);
    }
    assert!(world.ecs.get::<&Health>(factory.1).unwrap().current > hurt, "it never began");
}

/// The tick each wreck went, and the tick the generator at cell (150, 150) was begun, for an order
/// to build it given to the first of `builders` engineers, which the others assist.
fn build_over(world: &mut SimWorld, wrecks: &[SimId], builders: usize) -> (Vec<Option<u32>>, Option<u32>) {
    let ids: Vec<SimId> = (0..builders).map(|index| world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, Vec2Fp::new(fp_int(2_975), fp_int(2_990 + 25 * index as i32)))).collect();
    let mut commands = vec![SimCommand::Build { units: vec![ids[0]], blueprint: world.blueprints.id("power_generator"), cell_x: 150, cell_y: 150, queued: false }];
    if builders > 1 {
        commands.push(SimCommand::Assist { units: ids[1..].to_vec(), target: ids[0] });
    }
    world.advance_tick(&commands);
    let mut gone = vec![None; wrecks.len()];
    for tick in 1..400 {
        world.advance_tick(&[]);
        for (at, wreck) in wrecks.iter().enumerate() {
            if gone[at].is_none() && world.wrecks.binary_search_by_key(wreck, |wreck| wreck.0).is_err() {
                gone[at] = Some(tick);
            }
        }
        if !world.structures.is_empty() {
            return (gone, Some(tick));
        }
    }
    (gone, None)
}

/// A rock of radius 8, holding 40 materiel, made into debris if asked.
fn lying_at(world: &mut SimWorld, x: i32, y: i32, debris: bool) -> SimId {
    let id = world.spawn_scenery(WreckKind::Rock, Vec2Fp::new(fp_int(x), fp_int(y)), fp_int(8));
    if debris {
        let index = world.wrecks.binary_search_by_key(&id, |wreck| wreck.0).unwrap();
        world.ecs.get::<&mut Wreck>(world.wrecks[index].1).unwrap().kind = WreckKind::Debris;
    }
    id
}

/// The generator's ground is from (3000, 3000) to (3020, 3020).
#[test]
fn a_builder_reclaims_what_a_structure_would_touch_before_it_starts() {
    let mut world = world();
    let before = world.economies[0].mass;
    // Debris on the ground, debris and a rock reaching onto it, and debris that only meets its edge.
    let touching = [lying_at(&mut world, 3_010, 3_010, true), lying_at(&mut world, 3_026, 3_010, true), lying_at(&mut world, 3_010, 3_027, false)];
    let beside = lying_at(&mut world, 2_992, 3_010, true);
    let (gone, begun) = build_over(&mut world, &touching, 1);
    let begun = begun.expect("the generator is begun");
    assert!(gone.iter().all(|gone| gone.is_some_and(|gone| gone <= begun)), "{gone:?}, begun at {begun}");
    // 120 materiel at 10 a second.
    assert!((120..=130).contains(&begun), "begun at {begun}");
    assert!(world.wrecks.iter().any(|wreck| wreck.0 == beside), "what does not touch it stays");
    let gained = (world.economies[0].mass - before).to_num::<f64>();
    assert!((115.0..=121.0).contains(&gained), "gained {gained} materiel");
}

#[test]
fn builders_assisting_help_to_clear_the_ground() {
    let mut alone = world();
    let wreck = lying_at(&mut alone, 3_010, 3_010, true);
    let (_, alone) = build_over(&mut alone, &[wreck], 1);
    let mut helped = world();
    let wreck = lying_at(&mut helped, 3_010, 3_010, true);
    let (_, helped) = build_over(&mut helped, &[wreck], 2);
    let (alone, helped) = (alone.unwrap(), helped.unwrap());
    assert!(helped + 15 < alone, "begun at {helped} with help, and {alone} alone");
}

/// A structure that could not start on its ground is given up at once, with nothing reclaimed.
#[test]
fn nothing_is_reclaimed_for_a_structure_that_cannot_start() {
    let mut world = world();
    let wreck = lying_at(&mut world, 3_010, 3_010, true);
    world.deposits.push((150, 150));
    world.deposits.sort_unstable();
    let (gone, begun) = build_over(&mut world, &[wreck], 1);
    assert_eq!((gone[0], begun), (None, None));
}

fn spot(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

/// An engineer told to attack-move, or to move, past two wrecks near its way and one far from it:
/// how many are left when it gets there, or after two minutes.
fn walk_past_wrecks(command: impl Fn(SimId) -> Vec<SimCommand>) -> (SimWorld, SimId) {
    let mut world = world();
    let engineer = world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, spot(3_000, 3_000));
    lying_at(&mut world, 3_400, 3_150, true);
    lying_at(&mut world, 3_500, 2_900, false);
    lying_at(&mut world, 3_500, 4_500, true);
    world.advance_tick(&command(engineer));
    for _ in 0..1_200 {
        world.advance_tick(&[]);
    }
    let end = world.unit_position(engineer).unwrap().xy();
    assert!(end.distance_squared(&spot(4_000, 3_000)) < spot(0, 0).distance_squared(&spot(60, 0)), "it goes on to where it was sent: {end:?}");
    assert!(world.ecs.get::<&Builder>(world.unit_entity(engineer).unwrap()).unwrap().tasks.is_empty());
    (world, engineer)
}

#[test]
fn an_engineer_on_an_attack_move_reclaims_on_its_way_and_goes_on() {
    let goal = spot(4_000, 3_000);
    let (world, _) = walk_past_wrecks(|id| vec![SimCommand::AttackMove { units: vec![id], goal }]);
    assert_eq!(world.wrecks.len(), 1, "only the one far from its way is left");
    let (world, _) = walk_past_wrecks(|id| vec![SimCommand::Move { units: vec![id], goal }]);
    assert_eq!(world.wrecks.len(), 3, "a move passes them by");
    // Queued behind a move, and with a move queued behind it.
    let (world, _) = walk_past_wrecks(|id| {
        let units = vec![id];
        vec![
            SimCommand::Move { units: units.clone(), goal: spot(3_050, 3_000) },
            SimCommand::QueueMove { units: units.clone(), goal: spot(3_700, 3_000), attack: true },
            SimCommand::QueueMove { units, goal, attack: false },
        ]
    });
    assert_eq!(world.wrecks.len(), 1);
}

#[test]
fn an_order_to_stop_ends_a_reclaiming_attack_move_and_lets_its_route_go() {
    let mut world = world();
    let engineer = world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, spot(3_000, 3_000));
    let wreck = lying_at(&mut world, 3_100, 3_000, true);
    world.advance_tick(&[SimCommand::AttackMove { units: vec![engineer], goal: spot(4_000, 3_000) }]);
    let reclaiming = |world: &SimWorld| world.ecs.get::<&Builder>(world.unit_entity(engineer).unwrap()).unwrap().tasks.first() == Some(&BuildTask::Reclaim { target: wreck });
    assert!((0..20).any(|_| {
        world.advance_tick(&[]);
        reclaiming(&world)
    }));
    world.advance_tick(&[SimCommand::Stop { units: vec![engineer] }]);
    world.advance_tick(&[]);
    assert!(world.ecs.get::<&Builder>(world.unit_entity(engineer).unwrap()).unwrap().tasks.is_empty());
    assert!(world.flow_field.references().is_empty(), "{:?}", world.flow_field.references());
}

/// A wreck walled off from it is given up, and does not hold the engineer up again.
#[test]
fn an_engineer_on_an_attack_move_gives_up_a_wreck_it_cannot_get_to() {
    let mut world = world();
    let wall = world.blueprints.id("wall");
    let engineer = world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, spot(3_000, 3_000));
    let wreck = lying_at(&mut world, 3_410, 3_250, true);
    // A square of walls round it, wider than an engineer reaches.
    for step in 0..=24 {
        for (x, y) in [(158 + step, 150), (158 + step, 174), (158, 150 + step), (182, 150 + step)] {
            world.spawn_finished_structure(wall, Team::Red, x, y);
        }
    }
    world.advance_tick(&[SimCommand::AttackMove { units: vec![engineer], goal: spot(4_000, 3_000) }]);
    for _ in 0..1_500 {
        world.advance_tick(&[]);
    }
    let end = world.unit_position(engineer).unwrap().xy();
    assert!(end.x > fp_int(3_900), "it goes on: {end:?}");
    assert!(world.wrecks.iter().any(|entry| entry.0 == wreck));
    assert_eq!(world.ecs.get::<&Builder>(world.unit_entity(engineer).unwrap()).unwrap().cut_off, [wreck], "it tried once");
}
