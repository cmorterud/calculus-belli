//! Builders' orders on structures being built: assisting a factory site carries on into its
//! production, and a new order takes a builder off what it was building.

use sim_core::math::fp::{fp_int, Vec2Fp};
use sim_core::sim::blueprints::Res;
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{Builder, BuildTask, Construction, SimId, Team};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::sim::world::SimWorld;

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

fn rich_world() -> SimWorld {
    let config = SimConfig { map_units: 5_120, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    for economy in &mut world.economies {
        for value in [&mut economy.base_mass_capacity, &mut economy.mass_capacity, &mut economy.mass] {
            *value = Res::from_num(100_000);
        }
        for value in [&mut economy.base_energy_capacity, &mut economy.energy_capacity, &mut economy.energy] {
            *value = Res::from_num(5_000_000);
        }
    }
    world
}

fn tasks(world: &SimWorld, id: SimId) -> Vec<BuildTask> {
    world.ecs.get::<&Builder>(world.unit_entity(id).unwrap()).unwrap().tasks.clone()
}

/// The site a builder's first task is building, once it has started one.
fn site_of(world: &SimWorld, id: SimId) -> Option<SimId> {
    match tasks(world, id).first() {
        Some(BuildTask::Build { site, .. }) => *site,
        _ => None,
    }
}

fn progress(world: &SimWorld, site: SimId) -> Option<Res> {
    world.unit_entity(site).and_then(|entity| world.ecs.get::<&Construction>(entity).ok().map(|construction| construction.progress))
}

fn run_until(world: &mut SimWorld, ticks: u32, mut done: impl FnMut(&SimWorld) -> bool) -> bool {
    for _ in 0..ticks {
        if done(world) {
            return true;
        }
        world.advance_tick(&[]);
    }
    done(world)
}

#[test]
fn builders_assisting_a_factory_site_go_on_to_help_it_build_units() {
    let mut world = rich_world();
    let commander = world.spawn_mobile(world.blueprints.id("command_rig"), Team::Blue, point(1_000, 1_000));
    let engineer = world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, point(1_000, 1_060));
    let factory_kind = world.blueprints.id("air_factory");
    world.advance_tick(&[SimCommand::Build { units: vec![commander], blueprint: factory_kind, cell_x: 60, cell_y: 50, queued: false }]);
    assert!(run_until(&mut world, 600, |world| site_of(world, commander).is_some()), "the commander should start the factory");
    let site = site_of(&world, commander).unwrap();
    // A right-click on the site, by the engineer and by the commander building it.
    world.advance_tick(&[SimCommand::Assist { units: vec![engineer, commander], target: site }]);
    assert!(run_until(&mut world, 5_000, |world| progress(world, site).is_none()), "the factory should be finished");
    // Nothing is queued for a while, and they wait by it.
    for _ in 0..200 {
        world.advance_tick(&[]);
    }
    let bomber = world.blueprints.id("t1_bomber");
    world.advance_tick(&[SimCommand::QueueUnit { factory: site, blueprint: bomber, count: 1 }]);
    world.advance_tick(&[]);
    world.advance_tick(&[]);
    let links = world.snapshot().work_links;
    for builder in [engineer, commander] {
        assert_eq!(tasks(&world, builder).first(), Some(&BuildTask::Assist { target: site }), "{builder:?} should stay on the factory");
        assert!(links.iter().any(|link| link.builder == builder), "{builder:?} should be helping build the factory's bomber");
    }
}

#[test]
fn a_builder_given_a_new_structure_stops_building_the_last_one() {
    let mut world = rich_world();
    let builder = world.spawn_mobile(world.blueprints.id("command_rig"), Team::Blue, point(1_000, 1_000));
    world.install_enhancement(builder, world.blueprints.enhancement_id("t2_fabrication"));
    let (factory_kind, generator_kind) = (world.blueprints.id("air_factory"), world.blueprints.id("power_generator_t2"));
    world.advance_tick(&[SimCommand::Build { units: vec![builder], blueprint: factory_kind, cell_x: 60, cell_y: 50, queued: false }]);
    assert!(run_until(&mut world, 600, |world| site_of(world, builder).is_some_and(|site| progress(world, site).is_some_and(|done| done > Res::from_num(0.1)))));
    let factory = site_of(&world, builder).unwrap();
    // A new order, not queued, for a T2 generator a little way off.
    world.advance_tick(&[SimCommand::Build { units: vec![builder], blueprint: generator_kind, cell_x: 40, cell_y: 50, queued: false }]);
    let stopped_at = progress(&world, factory).unwrap();
    let mut generator = None;
    for _ in 0..300 {
        world.advance_tick(&[]);
        generator = generator.or_else(|| site_of(&world, builder).filter(|&site| site != factory));
    }
    let generator = generator.expect("the builder should start the generator");
    assert!(progress(&world, generator).is_some_and(|done| done > Res::ZERO) || world.unit_entity(generator).is_some(), "the generator is under way");
    assert_eq!(progress(&world, factory), Some(stopped_at), "the factory should wait, with nobody building it");
}

/// A selection of a commander that can build T2 and a T1 engineer that cannot, both building a
/// factory, told to build a T2 generator: the engineer used to go on building the factory, so
/// that both went up at once. It now helps the commander with the generator.
#[test]
fn builders_that_cannot_build_a_new_structure_help_those_that_can() {
    let mut world = rich_world();
    let commander = world.spawn_mobile(world.blueprints.id("command_rig"), Team::Blue, point(1_000, 1_000));
    world.install_enhancement(commander, world.blueprints.enhancement_id("t2_fabrication"));
    let engineer = world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, point(1_000, 1_060));
    let (factory_kind, generator_kind) = (world.blueprints.id("air_factory"), world.blueprints.id("power_generator_t2"));
    let both = vec![commander, engineer];
    world.advance_tick(&[SimCommand::Build { units: both.clone(), blueprint: factory_kind, cell_x: 60, cell_y: 50, queued: false }]);
    assert!(run_until(&mut world, 600, |world| site_of(world, commander).is_some_and(|site| progress(world, site).is_some_and(|done| done > Res::from_num(0.1)))));
    let factory = site_of(&world, commander).unwrap();
    world.advance_tick(&[SimCommand::Build { units: both, blueprint: generator_kind, cell_x: 40, cell_y: 50, queued: false }]);
    assert_eq!(tasks(&world, engineer), [BuildTask::Assist { target: commander }], "the engineer should help the commander");
    let stopped_at = progress(&world, factory).unwrap();
    // Not so long that the two finish the T2 generator (1,090 build time at about 57 build power).
    for _ in 0..120 {
        world.advance_tick(&[]);
    }
    assert_eq!(progress(&world, factory), Some(stopped_at), "nobody should go on building the factory");
    let generator = site_of(&world, commander).filter(|&site| site != factory).expect("the commander should be building the generator");
    let links = world.snapshot().work_links;
    assert!(links.iter().any(|link| link.builder == engineer), "the engineer should be working on the generator {generator:?}");
}

fn queue(world: &SimWorld, factory: SimId) -> Vec<sim_core::sim::blueprints::BlueprintId> {
    world.ecs.get::<&sim_core::sim::components::Factory>(world.unit_entity(factory).unwrap()).unwrap().queue.clone()
}

/// A factory told to assist another builds off that one's queue whenever it has nothing of its
/// own: it takes the next item the other has not started, so that both make units at once, and
/// the queue drains twice as fast.
#[test]
fn a_factory_assisting_another_builds_off_its_queue() {
    let mut world = rich_world();
    let factory = world.blueprints.id("land_factory_t1");
    let (x, y) = (world.spawn_finished_structure(factory, Team::Blue, 50, 50).unwrap(), world.spawn_finished_structure(factory, Team::Blue, 60, 50).unwrap());
    let tank = world.blueprints.id("t1_medium_tank");
    world.advance_tick(&[SimCommand::QueueUnit { factory: x, blueprint: tank, count: 4 }, SimCommand::Assist { units: vec![y], target: x }]);
    world.advance_tick(&[]);
    assert_eq!(queue(&world, y), vec![tank], "Y takes the next tank");
    assert_eq!(queue(&world, x).len(), 3, "X keeps the one it started and the rest");
    let tanks = |world: &SimWorld| world.units.iter().filter(|&&(_, entity)| world.ecs.get::<&sim_core::sim::components::Blueprinted>(entity).is_ok_and(|unit| unit.0 == tank)).count();
    // Two at a time: four tanks in the time X alone takes for two, and a little.
    let build = world.blueprints.get(tank).build_time.to_num::<f64>() * 10.0 / 20.0;
    for _ in 0..(build * 2.0) as u32 + 20 {
        world.advance_tick(&[]);
    }
    assert_eq!(tanks(&world), 4, "both should have built two");
    assert!(queue(&world, x).is_empty() && queue(&world, y).is_empty());
    // Y builds nothing X does not ask for, and stops helping when told to.
    world.advance_tick(&[SimCommand::Stop { units: vec![y] }]);
    world.advance_tick(&[SimCommand::QueueUnit { factory: x, blueprint: tank, count: 3 }]);
    world.advance_tick(&[]);
    world.advance_tick(&[]);
    assert!(queue(&world, y).is_empty(), "stopped, it no longer helps");
}

/// It takes only what it can build itself, and leaves a repeating queue's cycle as it was.
#[test]
fn a_factory_assisting_takes_only_what_it_can_build_and_keeps_a_repeat() {
    let mut world = rich_world();
    let (t1, t2) = (world.blueprints.id("land_factory_t1"), world.blueprints.id("land_factory_t2"));
    let (x, y) = (world.spawn_finished_structure(t2, Team::Blue, 50, 50).unwrap(), world.spawn_finished_structure(t1, Team::Blue, 60, 50).unwrap());
    let (heavy, light) = (world.blueprints.id("t2_heavy_tank"), world.blueprints.id("t1_medium_tank"));
    world.advance_tick(&[
        SimCommand::QueueUnit { factory: x, blueprint: heavy, count: 2 },
        SimCommand::QueueUnit { factory: x, blueprint: light, count: 1 },
        SimCommand::SetRepeat { factory: x, repeat: true },
        SimCommand::Assist { units: vec![y], target: x },
    ]);
    world.advance_tick(&[]);
    assert_eq!(queue(&world, y), vec![light], "a T1 factory takes the T1 tank, not the heavy tanks");
    assert_eq!(queue(&world, x), vec![heavy, heavy, light], "on repeat, the tank goes round to the back of X's queue");
}

/// Helping a helper helps what it helps: a row of factories, each told to assist the next, all
/// build off the last one's queue, and what they make goes to its rally point.
#[test]
fn a_factory_assisting_a_helper_builds_off_the_queue_that_one_helps() {
    let mut world = rich_world();
    let factory = world.blueprints.id("land_factory_t1");
    let tank = world.blueprints.id("t1_medium_tank");
    // Both ways round, since factories take their items in the order they were built.
    for (row, reversed) in [(40, false), (60, true)] {
        let mut made: Vec<SimId> = (0..4).map(|index| world.spawn_finished_structure(factory, Team::Blue, 30 + 10 * index, row).unwrap()).collect();
        if reversed {
            made.reverse();
        }
        let assists = made.windows(2).map(|pair| SimCommand::Assist { units: vec![pair[1]], target: pair[0] });
        let mut orders = vec![SimCommand::QueueUnit { factory: made[0], blueprint: tank, count: 8 }];
        orders.extend(assists);
        world.advance_tick(&orders);
        for _ in 0..3 {
            world.advance_tick(&[]);
        }
        assert_eq!(made.iter().map(|&id| queue(&world, id).len()).collect::<Vec<_>>(), [5, 1, 1, 1], "every helper takes a tank, reversed: {reversed}");
        // A helper with work of its own does it, and those behind it still help the first.
        world.advance_tick(&[SimCommand::ClearQueue { factory: made[3] }, SimCommand::Assist { units: vec![made[3]], target: made[2] }]);
        world.advance_tick(&[]);
        assert_eq!(queue(&world, made[3]).len(), 1);
        assert_eq!(queue(&world, made[0]).len(), 4, "the last still takes from the first");
    }
}

/// Which factory's rally point each factory's units go to, as the interface is told.
fn rallies_from(world: &SimWorld, made: &[SimId]) -> Vec<SimId> {
    let factories = world.snapshot_for(Some(Team::Blue)).factories;
    made.iter().map(|&id| factories.iter().find(|factory| factory.id == id).unwrap().rally_from.unwrap_or(id)).collect()
}

/// A factory helping another sends what it makes to that one's rally point, though it has one of
/// its own, which it goes back to once it stops helping.
#[test]
fn a_helping_factory_sends_its_units_to_the_rally_point_of_the_one_it_helps() {
    let mut world = rich_world();
    let factory = world.blueprints.id("land_factory_t1");
    let tank = world.blueprints.id("t1_medium_tank");
    let (x, y) = (world.spawn_finished_structure(factory, Team::Blue, 50, 50).unwrap(), world.spawn_finished_structure(factory, Team::Blue, 60, 50).unwrap());
    let (shared, own) = (point(2_500, 4_000), point(4_500, 1_000));
    world.advance_tick(&[
        SimCommand::SetRally { factory: x, point: shared },
        SimCommand::SetRally { factory: y, point: own },
        SimCommand::Assist { units: vec![y], target: x },
        SimCommand::QueueUnit { factory: y, blueprint: tank, count: 1 },
        SimCommand::QueueUnit { factory: x, blueprint: tank, count: 3 },
    ]);
    let near = |world: &SimWorld, goal: Vec2Fp| {
        let place = |entity| world.ecs.get::<&sim_core::sim::components::Position>(entity).unwrap().0.xy();
        let is_tank = |entity| world.ecs.get::<&sim_core::sim::components::Blueprinted>(entity).is_ok_and(|unit| unit.0 == tank);
        world.units.iter().filter(|&&(_, entity)| is_tank(entity) && (place(entity).y - goal.y).abs() < fp_int(200) && (place(entity).x - goal.x).abs() < fp_int(200)).count()
    };
    assert_eq!(rallies_from(&world, &[x, y]), [x, x]);
    assert!(run_until(&mut world, 3_000, |world| near(world, shared) == 4), "all four gather at X's rally point, the one Y was told to build too");
    world.advance_tick(&[SimCommand::Stop { units: vec![y] }]);
    world.advance_tick(&[SimCommand::QueueUnit { factory: y, blueprint: tank, count: 1 }]);
    assert_eq!(rallies_from(&world, &[x, y]), [x, y]);
    assert!(run_until(&mut world, 3_000, |world| near(world, own) == 1), "on its own again, Y uses its own");
}

/// A line of helpers goes by the rally point at its head, or the nearest to it there is. In a
/// ring of them each keeps its own, rather than trading places.
#[test]
fn helpers_in_a_line_go_by_its_head_and_in_a_ring_by_their_own() {
    let mut world = rich_world();
    let factory = world.blueprints.id("land_factory_t1");
    let made: Vec<SimId> = (0..3).map(|index| world.spawn_finished_structure(factory, Team::Blue, 30 + 10 * index, 40).unwrap()).collect();
    let (a, b, c) = (made[0], made[1], made[2]);
    let rally = |factory: SimId, x: i32| SimCommand::SetRally { factory, point: point(x, 4_000) };
    world.advance_tick(&[SimCommand::Assist { units: vec![b], target: a }, SimCommand::Assist { units: vec![c], target: b }, rally(c, 3_000)]);
    assert_eq!(rallies_from(&world, &made), [a, b, c], "only the last has one, and uses it");
    world.advance_tick(&[rally(b, 2_000)]);
    assert_eq!(rallies_from(&world, &made), [a, b, b]);
    world.advance_tick(&[rally(a, 1_000)]);
    assert_eq!(rallies_from(&world, &made), [a, a, a]);
    world.advance_tick(&[SimCommand::Assist { units: vec![a], target: b }]);
    assert_eq!(rallies_from(&world, &made), [a, b, b], "the two help each other, and the third helps B");
}

/// The units a chain of helpers makes go to the rally point of the factory at its head.
#[test]
fn a_chain_of_helpers_shares_the_rally_point() {
    let mut world = rich_world();
    let factory = world.blueprints.id("land_factory_t1");
    let tank = world.blueprints.id("t1_medium_tank");
    let made: Vec<SimId> = (0..3).map(|index| world.spawn_finished_structure(factory, Team::Blue, 30 + 10 * index, 40).unwrap()).collect();
    let goal = point(2_500, 4_000);
    world.advance_tick(&[
        SimCommand::SetRally { factory: made[0], point: goal },
        SimCommand::QueueUnit { factory: made[0], blueprint: tank, count: 3 },
        SimCommand::Assist { units: vec![made[1]], target: made[0] },
        SimCommand::Assist { units: vec![made[2]], target: made[1] },
    ]);
    let near = |world: &SimWorld| {
        let place = |entity| world.ecs.get::<&sim_core::sim::components::Position>(entity).unwrap().0.xy();
        let is_tank = |entity| world.ecs.get::<&sim_core::sim::components::Blueprinted>(entity).is_ok_and(|unit| unit.0 == tank);
        world.units.iter().filter(|&&(_, entity)| is_tank(entity) && (place(entity).y - goal.y).abs() < fp_int(200) && (place(entity).x - goal.x).abs() < fp_int(200)).count()
    };
    assert!(run_until(&mut world, 3_000, |world| near(world) == 3), "all three tanks should gather at the first factory's rally point");
}

/// Factories told to help each other share what either is told to build, and nothing goes round
/// between them for good: each item is built once.
#[test]
fn factories_assisting_each_other_share_their_work() {
    let mut world = rich_world();
    let factory = world.blueprints.id("land_factory_t1");
    let tank = world.blueprints.id("t1_medium_tank");
    let made: Vec<SimId> = (0..3).map(|index| world.spawn_finished_structure(factory, Team::Blue, 30 + 10 * index, 40).unwrap()).collect();
    world.advance_tick(&[
        SimCommand::Assist { units: vec![made[0]], target: made[1] },
        SimCommand::Assist { units: vec![made[1]], target: made[2] },
        SimCommand::Assist { units: vec![made[2]], target: made[0] },
    ]);
    let tanks = |world: &SimWorld| world.units.iter().filter(|&&(_, entity)| world.ecs.get::<&sim_core::sim::components::Blueprinted>(entity).is_ok_and(|unit| unit.0 == tank)).count();
    for (round, &asked) in made.iter().enumerate() {
        world.advance_tick(&[SimCommand::QueueUnit { factory: asked, blueprint: tank, count: 3 }]);
        for _ in 0..3 {
            world.advance_tick(&[]);
        }
        assert!(made.iter().all(|&id| queue(&world, id) == [tank]), "each builds one, asked of {asked:?}");
        assert!(run_until(&mut world, 3_000, |world| made.iter().all(|&id| queue(world, id).is_empty())));
        assert_eq!(tanks(&world), 3 * (round + 1));
    }
    // With no energy or materiel nothing starts, and a lone item stays where it was ordered.
    for economy in &mut world.economies {
        economy.mass = Res::ZERO;
        economy.energy = Res::ZERO;
    }
    world.advance_tick(&[SimCommand::QueueUnit { factory: made[0], blueprint: tank, count: 1 }]);
    for _ in 0..5 {
        world.advance_tick(&[]);
        assert_eq!(queue(&world, made[0]), [tank], "it is not passed round");
    }
}

/// Factories that only help each other, with nothing queued by any, are idle: none of them showed on
/// the side bar, since each had another to help. In a row, the one at its head is the idle one.
#[test]
fn factories_that_only_assist_each_other_show_as_idle() {
    let mut world = rich_world();
    let factory = world.blueprints.id("land_factory_t1");
    let tank = world.blueprints.id("t1_medium_tank");
    let made: Vec<SimId> = (0..3).map(|index| world.spawn_finished_structure(factory, Team::Blue, 30 + 10 * index, 40).unwrap()).collect();
    let idle = |world: &SimWorld| world.snapshot_for(Some(Team::Blue)).idle_factories;
    world.advance_tick(&[SimCommand::Assist { units: vec![made[1]], target: made[0] }, SimCommand::Assist { units: vec![made[2]], target: made[1] }]);
    assert_eq!(idle(&world), [made[0]], "a row's head");
    world.advance_tick(&[SimCommand::Assist { units: vec![made[0]], target: made[2] }]);
    assert_eq!(idle(&world), made, "a ring");
    world.advance_tick(&[SimCommand::QueueUnit { factory: made[1], blueprint: tank, count: 1 }]);
    assert_eq!(idle(&world), [], "one has work, which the others help with");
}

/// Helping a factory has no end of its own, so an order queued behind it takes the builder off it:
/// it used to wait there for good. A site is finished first.
#[test]
fn an_order_queued_behind_helping_a_factory_is_carried_out() {
    let mut world = rich_world();
    let commander = world.spawn_mobile(world.blueprints.id("command_rig"), Team::Blue, point(1_000, 1_000));
    let engineer = world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, point(1_000, 1_060));
    let (factory_kind, generator_kind) = (world.blueprints.id("land_factory_t1"), world.blueprints.id("power_generator"));
    world.advance_tick(&[SimCommand::Build { units: vec![commander], blueprint: factory_kind, cell_x: 60, cell_y: 50, queued: false }]);
    assert!(run_until(&mut world, 600, |world| site_of(world, commander).is_some()), "the commander should start the factory");
    let factory = site_of(&world, commander).unwrap();
    let generator = |cell_x| SimCommand::Build { units: vec![engineer], blueprint: generator_kind, cell_x, cell_y: 50, queued: true };
    world.advance_tick(&[SimCommand::Assist { units: vec![engineer], target: factory }, generator(40)]);
    assert!(run_until(&mut world, 5_000, |world| {
        let unfinished = progress(world, factory).is_some();
        assert!(!unfinished || tasks(world, engineer).len() == 2, "the engineer left the site before it was finished");
        !unfinished
    }));
    assert!(run_until(&mut world, 100, |world| tasks(world, engineer).len() == 1), "the engineer should go on to the generator");
    // The factory at work, and helped, as the guide through a first match has it.
    let tank = world.blueprints.id("t1_medium_tank");
    world.advance_tick(&[SimCommand::QueueUnit { factory, blueprint: tank, count: 50 }, SimCommand::Assist { units: vec![engineer], target: factory }]);
    for _ in 0..50 {
        world.advance_tick(&[]);
    }
    assert_eq!(tasks(&world, engineer), [BuildTask::Assist { target: factory }], "with nothing behind it, it stays");
    world.advance_tick(&[generator(36)]);
    assert!(run_until(&mut world, 300, |world| site_of(world, engineer).is_some()), "the engineer should start the generator queued behind helping the factory");
}
