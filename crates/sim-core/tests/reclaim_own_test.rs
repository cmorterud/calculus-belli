//! Builders reclaiming their own player's units and structures: undoing a site for all that was
//! spent on it, and taking a finished unit apart for what its debris would hold.

use sim_core::math::fp::{fp_int, Fp, Vec2Fp};
use sim_core::sim::blueprints::Res;
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{BuildTask, Builder, Construction, Health, PlayerId, SimId, Team};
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

fn spot(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

fn engineer(world: &mut SimWorld, x: i32, y: i32) -> SimId {
    world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, spot(x, y))
}

fn stored(world: &SimWorld) -> (f64, f64) {
    (world.economies[0].mass.to_num(), world.economies[0].energy.to_num())
}

fn tasks(world: &SimWorld, id: SimId) -> Vec<BuildTask> {
    world.ecs.get::<&Builder>(world.unit_entity(id).unwrap()).unwrap().tasks.clone()
}

/// Runs until `target` is gone, and returns how many ticks that took.
fn until_gone(world: &mut SimWorld, target: SimId) -> u32 {
    for tick in 0..3_000 {
        if world.unit_entity(target).is_none() {
            return tick;
        }
        world.advance_tick(&[]);
        assert!(world.faults().is_empty(), "{:?}", world.faults());
    }
    panic!("it is still there");
}

/// Begins a T1 land factory with these engineers, and runs until it is past this share built.
fn begun_factory(world: &mut SimWorld, units: &[SimId], share: f64) -> SimId {
    let blueprint = world.blueprints.id("land_factory_t1");
    world.advance_tick(&[SimCommand::Build { units: units.to_vec(), blueprint, cell_x: 150, cell_y: 150, queued: false }]);
    for _ in 0..3_000 {
        world.advance_tick(&[]);
        let site = world.structures.first().copied();
        if let Some((id, entity)) = site {
            if world.ecs.get::<&Construction>(entity).is_ok_and(|site| site.progress.to_num::<f64>() > share) {
                return id;
            }
        }
    }
    panic!("never begun");
}

#[test]
fn undoing_a_site_gives_back_all_that_was_spent_on_it() {
    let mut world = world();
    let builder = engineer(&mut world, 2_980, 3_020);
    let before = stored(&world);
    let site = begun_factory(&mut world, &[builder], 0.4);
    let spent = stored(&world);
    assert!(before.0 - spent.0 > 50.0, "{before:?} then {spent:?}");
    world.advance_tick(&[SimCommand::Reclaim { units: vec![builder], target: site }]);
    until_gone(&mut world, site);
    let after = stored(&world);
    assert!((after.0 - before.0).abs() < 0.1 && (after.1 - before.1).abs() < 0.5, "{before:?} then {after:?}");
    assert!(world.wrecks.is_empty(), "no debris");
    assert!(world.structures.is_empty() && world.occupancy.is_empty(), "its ground is free again");
    assert_eq!((world.tallies[0].losses, world.tallies[0].mass_lost), (0, 0), "not a loss");
    world.advance_tick(&[]);
    assert!(tasks(&world, builder).is_empty());
    // And something else can go there.
    begun_factory(&mut world, &[builder], 0.1);
}

#[test]
fn a_site_half_undone_can_be_finished() {
    let mut world = world();
    let builder = engineer(&mut world, 2_980, 3_020);
    let before = stored(&world);
    let site = begun_factory(&mut world, &[builder], 0.5);
    world.advance_tick(&[SimCommand::Reclaim { units: vec![builder], target: site }]);
    for _ in 0..30 {
        world.advance_tick(&[]);
    }
    let entity = world.unit_entity(site).unwrap();
    let progress = world.ecs.get::<&Construction>(entity).unwrap().progress.to_num::<f64>();
    assert!(progress > 0.05 && progress < 0.45, "{progress}");
    world.advance_tick(&[SimCommand::Assist { units: vec![builder], target: site }]);
    for _ in 0..3_000 {
        world.advance_tick(&[]);
    }
    assert!(world.ecs.get::<&Construction>(entity).is_err(), "finished");
    let health = *world.ecs.get::<&Health>(entity).unwrap();
    assert!((health.max - health.current).to_num::<f64>() < health.max.to_num::<f64>() * 0.01, "{health:?}");
    let price = world.blueprints.get(world.blueprints.id("land_factory_t1")).mass.to_num::<f64>();
    let paid = before.0 - stored(&world).0;
    assert!((paid - price).abs() < price * 0.01, "paid {paid} for {price}");
}

#[test]
fn helpers_still_on_a_site_do_not_build_it_back_up() {
    let mut world = world();
    let (first, second) = (engineer(&mut world, 2_980, 3_020), engineer(&mut world, 2_980, 3_060));
    let site = begun_factory(&mut world, &[first, second], 0.4);
    world.advance_tick(&[SimCommand::Reclaim { units: vec![first], target: site }]);
    until_gone(&mut world, site);
    for _ in 0..5 {
        world.advance_tick(&[]);
    }
    assert!(tasks(&world, second).is_empty(), "the helper has nothing left to do: {:?}", tasks(&world, second));
}

/// What `units` take out of a finished unit or structure, and in how many ticks.
fn taken_apart(world: &mut SimWorld, builders: Vec<SimId>, target: SimId) -> (f64, u32) {
    let before = world.economies[0].mass_reclaimed_total;
    world.advance_tick(&[SimCommand::Reclaim { units: builders, target }]);
    let ticks = until_gone(world, target);
    ((world.economies[0].mass_reclaimed_total - before).to_num(), ticks)
}

#[test]
fn a_finished_unit_gives_what_its_debris_would_at_the_rate_of_debris() {
    let mut world = world();
    let builder = engineer(&mut world, 3_000, 3_000);
    let tank = world.blueprints.id("t1_medium_tank");
    let holds = world.blueprints.get(tank).debris_mass().to_num::<f64>();
    assert!((holds - world.blueprints.get(tank).mass.to_num::<f64>() * 0.81).abs() < 0.01);
    let target = world.spawn_mobile(tank, Team::Blue, spot(3_030, 3_000));
    let (gained, ticks) = taken_apart(&mut world, vec![builder], target);
    assert!((gained - holds).abs() < 0.05, "{gained} of {holds}");
    let power = world.ecs.get::<&Builder>(world.unit_entity(builder).unwrap()).unwrap().power.to_num::<f64>();
    let expected = holds / (power * 2.0) * 10.0;
    assert!((expected..expected + 12.0).contains(&f64::from(ticks)), "{ticks} ticks, where debris takes {expected}");
    assert!(world.wrecks.is_empty());
    // A damaged one holds less, and two builders share the work.
    let help = engineer(&mut world, 3_000, 3_020);
    let target = world.spawn_mobile(tank, Team::Blue, spot(3_030, 3_000));
    {
        let mut health = world.ecs.get::<&mut Health>(world.unit_entity(target).unwrap()).unwrap();
        health.current = health.max / 2;
    }
    let (gained, _) = taken_apart(&mut world, vec![builder, help], target);
    assert!((gained - holds / 2.0).abs() < 0.1, "{gained} of half {holds}");
}

/// Mending a unit half taken apart does not put back what was taken, or a plane on a pad, or a
/// unit that mends itself, would be a mine.
#[test]
fn what_was_taken_is_not_there_to_take_again() {
    let mut world = world();
    let builder = engineer(&mut world, 3_000, 3_000);
    let tank = world.blueprints.id("t2_heavy_tank");
    let holds = world.blueprints.get(tank).debris_mass().to_num::<f64>();
    let target = world.spawn_mobile(tank, Team::Blue, spot(3_030, 3_000));
    let entity = world.unit_entity(target).unwrap();
    world.advance_tick(&[SimCommand::Reclaim { units: vec![builder], target }]);
    while world.ecs.get::<&Health>(entity).is_ok_and(|health| health.current > health.max / 2) {
        world.advance_tick(&[]);
    }
    {
        let mut health = world.ecs.get::<&mut Health>(entity).unwrap();
        health.current = health.max;
    }
    until_gone(&mut world, target);
    let gained = world.economies[0].mass_reclaimed_total.to_num::<f64>();
    assert!((gained - holds).abs() < 0.1, "{gained} of {holds}");
}

/// A unit made cheaper by the structures beside its factory gives back less by the same share.
#[test]
fn a_unit_made_at_a_discount_is_not_reclaimed_at_a_profit() {
    let mut world = world();
    let factory = world.spawn_finished_structure(world.blueprints.id("land_factory_t1"), Team::Blue, 150, 150).unwrap();
    for (x, y) in [(150, 147), (150, 154)] {
        world.spawn_finished_structure(world.blueprints.id("mass_fabricator_t3"), Team::Blue, x, y).unwrap();
    }
    let tank = world.blueprints.id("t1_medium_tank");
    let count = world.units.len();
    world.advance_tick(&[SimCommand::QueueUnit { factory, blueprint: tank, count: 1 }]);
    while world.units.len() == count {
        world.advance_tick(&[]);
    }
    let target = world.units.last().unwrap().0;
    for _ in 0..100 {
        world.advance_tick(&[]);
    }
    let at = world.unit_position(target).unwrap();
    let builder = world.spawn_mobile(world.blueprints.id("t1_engineer"), Team::Blue, Vec2Fp::new(at.x + fp_int(30), at.y));
    let (gained, _) = taken_apart(&mut world, vec![builder], target);
    let holds = world.blueprints.get(tank).debris_mass().to_num::<f64>();
    assert!(gained > 1.0 && gained < holds * 0.9, "{gained} of {holds}");
}

#[test]
fn commanders_enemies_allies_and_itself_are_never_reclaimed() {
    let config = SimConfig { map_units: 10_240, terrain: TerrainStyle::Flat, fog_of_war: false, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    world.set_players(&[Team::Blue, Team::Blue, Team::Red]);
    let builder = engineer(&mut world, 3_000, 3_000);
    let commander = world.spawn_mobile(world.blueprints.id("command_rig"), Team::Blue, spot(3_040, 3_000));
    let enemy = world.spawn_mobile(world.blueprints.id("t1_land_scout"), Team::Red, spot(3_000, 3_040));
    let ally = world.spawn_mobile_for(world.blueprints.id("t1_engineer"), PlayerId(1), spot(2_960, 3_000));
    world.ecs.get::<&mut sim_core::sim::components::Combat>(world.unit_entity(commander).unwrap()).unwrap().range = Fp::ZERO;
    for target in [commander, enemy, ally, builder] {
        world.advance_tick(&[SimCommand::Reclaim { units: vec![builder], target }]);
        for _ in 0..40 {
            world.advance_tick(&[]);
        }
        assert!(world.unit_entity(target).is_some(), "{target:?}");
        assert!(tasks(&world, builder).is_empty(), "{target:?}: refused at once");
        assert_eq!(world.economies[0].mass_reclaimed_total, Res::ZERO);
    }
}

/// An aircraft is out of a builder's reach until it is down.
#[test]
fn an_aircraft_is_reclaimed_once_it_has_landed() {
    let mut world = world();
    let builder = engineer(&mut world, 3_000, 3_000);
    let plane = world.spawn_mobile(world.blueprints.id("t1_interceptor"), Team::Blue, spot(3_030, 3_000));
    let (gained, _) = taken_apart(&mut world, vec![builder], plane);
    assert!(gained > 1.0);
}
