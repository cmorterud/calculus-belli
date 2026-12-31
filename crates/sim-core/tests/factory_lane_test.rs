//! Land factories that touch: their units leave by the doors, along the open aprons before them,
//! and never through a wall.

use sim_core::math::fp::{fp_int, Vec2Fp};
use sim_core::sim::blueprints::Res;
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{Factory, Footprint, LeavingFactory, OrderKind, Position, SimId, Team, UnitStats};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::sim::world::SimWorld;

const CELL: i32 = 20;

fn test_world() -> SimWorld {
    let config = SimConfig { map_units: 5_120, terrain: TerrainStyle::Flat, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    for economy in &mut world.economies {
        economy.base_mass_capacity = Res::from_num(500_000);
        economy.base_energy_capacity = Res::from_num(5_000_000);
        economy.mass_capacity = economy.base_mass_capacity;
        economy.energy_capacity = economy.base_energy_capacity;
        economy.mass = economy.mass_capacity;
        economy.energy = economy.energy_capacity;
    }
    world
}

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

fn at(world: &SimWorld, unit: SimId) -> Vec2Fp {
    world.ecs.get::<&Position>(world.unit_entity(unit).unwrap()).unwrap().0.xy()
}

fn build(world: &mut SimWorld, key: &str, x: u32, y: u32) -> SimId {
    let blueprint = world.blueprints.id(key);
    world.spawn_finished_structure(blueprint, Team::Blue, x, y).unwrap_or_else(|| panic!("{key} fits at {x}, {y}"))
}

/// Three factories that touch, with their middle one's id.
fn row(world: &mut SimWorld, key: &str) -> Vec<SimId> {
    (0..3).map(|index| build(world, key, 46 + index * 4, 50)).collect()
}

fn mobile(world: &SimWorld) -> Vec<SimId> {
    world.units.iter().filter(|(_, entity)| world.ecs.get::<&UnitStats>(*entity).is_ok_and(|stats| !stats.is_structure)).map(|unit| unit.0).collect()
}

/// Runs, checking on each tick that nobody is inside a factory's walls but on its way out by a door.
fn run_by_the_doors(world: &mut SimWorld, factories: &[SimId], ticks: u32) {
    for _ in 0..ticks {
        world.advance_tick(&[]);
        for unit in mobile(world) {
            let here = at(world, unit);
            let leaving = world.ecs.get::<&LeavingFactory>(world.unit_entity(unit).unwrap()).is_ok();
            for &factory in factories {
                let center = at(world, factory);
                let (dx, dy) = ((here.x - center.x).abs(), (here.y - center.y).abs());
                // Less a hair: a unit may stand on the line itself.
                let inside = dx < fp_int(CELL - 1) && dy < fp_int(2 * CELL - 1);
                assert!(!inside || (leaving && dy == fp_int(0)), "unit {unit:?} is in the walls of {factory:?}, {dx}, {dy} from its middle, leaving {leaving}, {:?}", world.unit_order(unit));
            }
        }
    }
}

#[test]
fn factories_that_touch_send_every_unit_out_by_the_doors_to_the_rally() {
    // The rally east and west along the row, and north and south of it.
    for rally in [point(1_700, 1_040), point(400, 1_040), point(1_040, 500), point(1_040, 1_600)] {
        for key in ["land_factory_t1", "land_factory_t2", "land_factory_t3"] {
            let mut world = test_world();
            let factories = row(&mut world, key);
            let made: Vec<_> = world.blueprints.get(world.blueprints.id(key)).builds.iter().copied().filter(|&unit| !world.blueprints.get(unit).is_structure()).collect();
            let mut orders = Vec::new();
            for (index, &factory) in factories.iter().enumerate() {
                orders.push(SimCommand::SetRally { factory, point: rally });
                for &blueprint in made.iter().skip(index).step_by(3) {
                    orders.push(SimCommand::QueueUnit { factory, blueprint, count: 1 });
                }
            }
            world.advance_tick(&orders);
            let mut ticks = 0;
            while factories.iter().any(|&factory| !world.ecs.get::<&Factory>(world.unit_entity(factory).unwrap()).unwrap().queue.is_empty()) || mobile(&world).iter().any(|&unit| world.unit_order(unit).is_none_or(|order| order.kind != OrderKind::Idle)) {
                run_by_the_doors(&mut world, &factories, 50);
                ticks += 50;
                assert!(ticks < 40_000, "{key}: {} of {} units out, {:?}", mobile(&world).len(), made.len(), mobile(&world).iter().map(|&u| (world.unit_order(u).map(|o| o.kind), at(&world, u))).collect::<Vec<_>>());
            }
            run_by_the_doors(&mut world, &factories, 600);
            assert!(mobile(&world).len() >= 6, "{key} made {}", mobile(&world).len());
            for unit in mobile(&world) {
                assert!(at(&world, unit).distance_squared(&rally) < 450 * 450, "{key}: {unit:?} is at {:?}, not by {rally:?}", at(&world, unit));
            }
        }
    }
}

#[test]
fn with_no_rally_point_units_do_not_stop_in_the_lane() {
    let mut world = test_world();
    let factories = row(&mut world, "land_factory_t1");
    let tank = world.blueprints.id("t1_medium_tank");
    world.advance_tick(&[SimCommand::QueueUnit { factory: factories[1], blueprint: tank, count: 10 }]);
    run_by_the_doors(&mut world, &factories, 6_000);
    let tanks = mobile(&world);
    assert_eq!(tanks.len(), 10);
    for unit in tanks {
        let (x, y) = world.terrain.unit_cell_of(at(&world, unit));
        assert!(!world.is_built_on(x as u32, y as u32), "{unit:?} stands in the lane at {x}, {y}");
    }
}

#[test]
fn a_block_of_factories_three_by_three_lets_its_middle_one_work() {
    let mut world = test_world();
    let factories: Vec<_> = (0..9).map(|index| build(&mut world, "land_factory_t1", 46 + index % 3 * 4, 46 + index / 3 * 4)).collect();
    let rally = point(1_700, 1_040);
    let tank = world.blueprints.id("t1_medium_tank");
    world.advance_tick(&[SimCommand::SetRally { factory: factories[4], point: rally }, SimCommand::QueueUnit { factory: factories[4], blueprint: tank, count: 5 }]);
    run_by_the_doors(&mut world, &factories, 4_000);
    let tanks = mobile(&world);
    assert_eq!(tanks.len(), 5);
    for unit in tanks {
        assert!(at(&world, unit).distance_squared(&rally) < 200 * 200, "{unit:?} is at {:?}", at(&world, unit));
    }
}

#[test]
fn an_order_across_a_row_goes_through_the_lane_between_two_factories() {
    let mut world = test_world();
    let factories = row(&mut world, "land_factory_t1");
    let blueprint = world.blueprints.id("t1_medium_tank");
    let tank = world.spawn_mobile(blueprint, Team::Blue, point(1_000, 940));
    world.advance_tick(&[SimCommand::Move { units: vec![tank], goal: point(1_000, 1_140) }]);
    let mut in_the_lane = false;
    for _ in 0..400 {
        run_by_the_doors(&mut world, &factories, 1);
        let (x, y) = world.terrain.unit_cell_of(at(&world, tank));
        in_the_lane |= world.is_built_on(x as u32, y as u32);
    }
    assert!(in_the_lane, "it went the long way round");
    assert!(at(&world, tank).distance_squared(&point(1_000, 1_140)) < 30 * 30, "it is at {:?}", at(&world, tank));
}

#[test]
fn nothing_is_built_on_an_apron_and_a_factory_gone_leaves_open_ground() {
    let mut world = test_world();
    let factory = build(&mut world, "land_factory_t1", 50, 50);
    let generator = world.blueprints.id("power_generator");
    for y in 50..54 {
        for x in 50..54 {
            assert!(!world.can_place(generator, x, y), "a generator on the factory, at {x}, {y}");
            assert_eq!(world.terrain.cell_is_open(x, y), x == 50 || x == 53, "cell {x}, {y}");
        }
    }
    assert!(world.can_place(generator, 49, 50) && world.can_place(generator, 54, 50), "beside it is free");
    assert!(world.ecs.get::<&Footprint>(world.unit_entity(factory).unwrap()).is_ok_and(|footprint| footprint.size == 4));
    world.advance_tick(&[SimCommand::SelfDestruct { units: vec![factory] }]);
    for _ in 0..400 {
        world.advance_tick(&[]);
    }
    assert!((50..54).all(|x| world.can_place(generator, x, 51)), "its ground is free again");
}
