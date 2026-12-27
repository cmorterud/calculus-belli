//! Orders that make no sense, as a changed or broken game could send online (2026-12-27). Each one
//! used to stop the match, for every player in it, or leave a unit in a state no order could.

use sim_core::math::fp::{fp_int, Fp, Vec2Fp};
use sim_core::sim::blueprints::{BlueprintId, EnhancementId};
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{BuildTask, SimId, Team};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::sim::world::SimWorld;

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

fn world() -> (SimWorld, SimId, SimId) {
    let mut world = SimWorld::new(SimConfig { map_units: 5_120, terrain: TerrainStyle::Flat, ..SimConfig::default() }, 1);
    let commander = world.spawn_mobile(world.blueprints.id("command_rig"), Team::Blue, point(1_000, 1_000));
    let factory = world.spawn_finished_structure(world.blueprints.id("land_factory_t1"), Team::Blue, 100, 100).expect("room");
    world.advance_tick(&[]);
    (world, commander, factory)
}

/// An order for the commander or the factory, given a unit that does not exist and a generator.
type Order = fn(SimId, SimId, BlueprintId, BlueprintId) -> SimCommand;

/// Each order alone does nothing at all: the world is the one that was given no order.
#[test]
fn an_order_for_what_there_is_none_of_does_nothing() {
    let none = BlueprintId(u16::MAX);
    let generator = world().0.blueprints.id("power_generator");
    let orders: Vec<Order> = vec![
        |unit, _, none, _| SimCommand::Build { units: vec![unit], blueprint: none, cell_x: 60, cell_y: 60, queued: false },
        |unit, _, _, generator| SimCommand::Build { units: vec![unit], blueprint: generator, cell_x: u32::MAX, cell_y: 60, queued: false },
        |unit, _, _, generator| SimCommand::Build { units: vec![unit], blueprint: generator, cell_x: 60, cell_y: 256, queued: false },
        |_, factory, none, _| SimCommand::QueueUnit { factory, blueprint: none, count: 1 },
        |unit, _, _, _| SimCommand::Enhance { units: vec![unit], enhancement: EnhancementId(u16::MAX) },
        |unit, _, none, _| SimCommand::QueueTask { units: vec![unit], task: BuildTask::Build { blueprint: none, cell_x: 60, cell_y: 60, site: None } },
        |unit, _, none, _| SimCommand::Faced {
            order: Box::new(SimCommand::Build { units: vec![unit], blueprint: none, cell_x: 60, cell_y: 60, queued: false }),
            facing: point(1, 0),
        },
    ];
    for order in orders {
        let ((mut ordered, commander, factory), (mut plain, ..)) = (world(), world());
        let order = order(commander, factory, none, generator);
        ordered.advance_tick(std::slice::from_ref(&order));
        plain.advance_tick(&[]);
        for tick in 0..20 {
            assert_eq!(ordered.compute_checksum(), plain.compute_checksum(), "{order:?}, {tick} ticks later");
            ordered.advance_tick(&[]);
            plain.advance_tick(&[]);
        }
    }
}

/// A unit named twice in an order is given it once: twice in a patrol, it was twice in the list of
/// patrols, and the match stopped when it died.
#[test]
fn a_unit_named_twice_is_ordered_once() {
    let (mut twice, unit, _) = world();
    let (mut once, ..) = world();
    let patrol = |units: Vec<SimId>| SimCommand::Patrol { units, points: vec![point(2_000, 1_000), point(2_000, 2_000)], queued: false };
    twice.advance_tick(&[patrol(vec![unit, unit, unit])]);
    once.advance_tick(&[patrol(vec![unit])]);
    assert_eq!(twice.compute_checksum(), once.compute_checksum());
    assert_eq!(twice.faults(), vec![]);
}

/// A place far off the map is the nearest on it, as far off as a coordinate goes.
#[test]
fn a_place_off_the_map_is_taken_as_the_nearest_on_it() {
    let (mut world, unit, _) = world();
    world.advance_tick(&[SimCommand::Move { units: vec![unit], goal: Vec2Fp::new(Fp::MIN, Fp::MAX) }]);
    for _ in 0..50 {
        world.advance_tick(&[]);
    }
    let at = world.unit_position(unit).unwrap();
    assert!(at.x < fp_int(1_000) && at.y > fp_int(1_000), "it goes that way: {at:?}");
}
