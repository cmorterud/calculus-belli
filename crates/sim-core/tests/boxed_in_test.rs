//! Units and gaps closed off by their own side's structures: no factory drives a unit into one,
//! and a unit in one gets out when it is given somewhere to go.

use sim_core::math::fp::{fp_int, Vec2Fp};
use sim_core::sim::blueprints::{BlueprintId, Res};
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{Position, SimId, Team, UnitStats};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::sim::world::SimWorld;

const CELL: i32 = 20;

fn test_world() -> SimWorld {
    let config = SimConfig { map_units: 5_120, terrain: TerrainStyle::Flat, ..SimConfig::default() };
    let mut world = SimWorld::new(config, 1);
    for economy in &mut world.economies {
        economy.base_mass_capacity = Res::from_num(100_000);
        economy.base_energy_capacity = Res::from_num(1_000_000);
        economy.mass_capacity = economy.base_mass_capacity;
        economy.energy_capacity = economy.base_energy_capacity;
        economy.mass = economy.mass_capacity;
        economy.energy = economy.energy_capacity;
    }
    world
}

fn id(world: &SimWorld, key: &str) -> BlueprintId {
    world.blueprints.id(key)
}

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

fn middle(cell_x: i32, cell_y: i32) -> Vec2Fp {
    point(cell_x * CELL + CELL / 2, cell_y * CELL + CELL / 2)
}

fn at(world: &SimWorld, unit: SimId) -> Vec2Fp {
    world.ecs.get::<&Position>(world.unit_entity(unit).unwrap()).unwrap().0.xy()
}

fn near(a: Vec2Fp, b: Vec2Fp, reach: i32) -> bool {
    a.distance_squared(&b) < i64::from(reach).pow(2)
}

fn cell(world: &SimWorld, unit: SimId) -> (usize, usize) {
    world.terrain.unit_cell_of(at(world, unit))
}

fn build(world: &mut SimWorld, key: &str, team: Team, x: u32, y: u32) -> SimId {
    let blueprint = id(world, key);
    world.spawn_finished_structure(blueprint, team, x, y).unwrap_or_else(|| panic!("{key} fits at {x}, {y}"))
}

fn tank(world: &mut SimWorld, at: Vec2Fp) -> SimId {
    let blueprint = id(world, "t1_medium_tank");
    world.spawn_mobile(blueprint, Team::Blue, at)
}

fn run(world: &mut SimWorld, ticks: u32) {
    for _ in 0..ticks {
        world.advance_tick(&[]);
    }
}

fn mobile(world: &SimWorld) -> Vec<SimId> {
    world.units.iter().filter(|&&(_, entity)| world.ecs.get::<&UnitStats>(entity).is_ok_and(|stats| !stats.is_structure)).map(|&(id, _)| id).collect()
}

/// The three factories of the base in the report (2026-12-31), Caldera at 13:50: two side by side
/// with one column of cells between them, a generator closing it at the bottom, a row of
/// generators over both with one cell left open over the gap, and over that cell another
/// structure, and a third factory to its left. The gap is column 54, rows 49 to 52.
struct Base {
    left: SimId,
    right: SimId,
    upper: SimId,
}

fn reported_base(world: &mut SimWorld) -> Base {
    let left = build(world, "land_factory_t1", Team::Blue, 50, 50);
    let right = build(world, "land_factory_t1", Team::Blue, 55, 50);
    let upper = build(world, "land_factory_t1", Team::Blue, 50, 45);
    for x in [50, 51, 52, 53, 55, 56, 57, 58] {
        build(world, "power_generator", Team::Blue, x, 49);
    }
    // Since the ground before a factory's doors is open (2026-12-31), the gap takes three to close
    // at the bottom, one for each factory's apron too.
    for x in [53, 55] {
        build(world, "power_generator", Team::Blue, x, 54);
    }
    build(world, "power_generator", Team::Blue, 54, 53);
    build(world, "power_generator", Team::Blue, 54, 48);
    Base { left, right, upper }
}

fn in_the_gap(world: &SimWorld, unit: SimId) -> bool {
    let (x, y) = cell(world, unit);
    x == 54 && (49..=52).contains(&y)
}

#[test]
fn factories_beside_a_closed_gap_drive_nothing_into_it() {
    let mut world = test_world();
    let base = reported_base(&mut world);
    // The rally point in the report: on the right factory's pad, near its left edge.
    let rally = point(55 * CELL + 25, 52 * CELL);
    let tank = id(&world, "t1_medium_tank");
    let factories = [base.left, base.right, base.upper];
    let mut orders = Vec::new();
    for factory in factories {
        orders.push(SimCommand::SetRally { factory, point: rally });
        orders.push(SimCommand::QueueUnit { factory, blueprint: tank, count: 4 });
    }
    world.advance_tick(&orders);
    for _ in 0..4_000 {
        world.advance_tick(&[]);
        for unit in mobile(&world) {
            assert!(!in_the_gap(&world, unit), "tank {unit:?} went into the closed gap at tick {}", world.current_tick);
        }
    }
    let tanks = mobile(&world);
    assert_eq!(tanks.len(), 12, "every tank was built");
    // And each can be sent away.
    let goal = point(3_000, 3_000);
    world.advance_tick(&[SimCommand::Move { units: tanks.clone(), goal }]);
    run(&mut world, 1_200);
    for unit in tanks {
        assert!(near(at(&world, unit), goal, 300), "tank {unit:?} is still at {:?}", at(&world, unit));
    }
}

/// Six tanks already in the gap, as they were in the report, given `order`: all of them must end
/// up out of it.
fn tanks_in_the_gap(world: &mut SimWorld) -> Vec<SimId> {
    reported_base(world);
    // All on one line across the gap, as the two factories left them.
    let tanks: Vec<SimId> = (0..6).map(|index| tank(world, point(54 * CELL + 3 + index * 3, 52 * CELL))).collect();
    run(world, 20);
    tanks
}

#[test]
fn tanks_in_a_closed_gap_drive_out_when_ordered_near_or_far() {
    // Just south of the gap, as in the report, then further off each way.
    for goal in [point(54 * CELL + 10, 58 * CELL), point(1_090, 2_500), point(3_000, 1_000), point(400, 400), point(1_090, 400)] {
        for attack_move in [false, true] {
            let mut world = test_world();
            let tanks = tanks_in_the_gap(&mut world);
            let units = tanks.clone();
            world.advance_tick(&[if attack_move { SimCommand::AttackMove { units, goal } } else { SimCommand::Move { units, goal } }]);
            run(&mut world, 600);
            for unit in tanks {
                assert!(!in_the_gap(&world, unit), "tank {unit:?} never left the gap for {goal:?}");
                assert!(near(at(&world, unit), goal, 120), "tank {unit:?} is at {:?}, not {goal:?}", at(&world, unit));
            }
        }
    }
}

#[test]
fn a_tank_in_a_gap_open_at_one_end_goes_round_to_a_spot_just_past_the_closed_one() {
    let mut world = test_world();
    build(&mut world, "land_factory_t1", Team::Blue, 50, 50);
    build(&mut world, "land_factory_t1", Team::Blue, 55, 50);
    build(&mut world, "power_generator", Team::Blue, 54, 53);
    let tanks: Vec<SimId> = (0..6).map(|index| tank(&mut world, point(54 * CELL + 3 + index * 3, 52 * CELL))).collect();
    let goal = middle(54, 57);
    world.advance_tick(&[SimCommand::Move { units: tanks.clone(), goal }]);
    run(&mut world, 600);
    for unit in tanks {
        assert!(near(at(&world, unit), goal, 120), "tank {unit:?} is at {:?}", at(&world, unit));
    }
}

#[test]
fn idle_tanks_in_line_across_a_gap_spread_along_it() {
    for count in 3..=6 {
        let mut world = test_world();
        reported_base(&mut world);
        let tanks: Vec<SimId> = (0..count).map(|index| tank(&mut world, point(54 * CELL + 2 + index * 16 / (count - 1), 51 * CELL))).collect();
        run(&mut world, 200);
        for (index, &one) in tanks.iter().enumerate() {
            for &other in &tanks[index + 1..] {
                // The gap is short of room for six, so they may touch, but not stand in each other.
                assert!(!near(at(&world, one), at(&world, other), 10), "of {count}, {one:?} at {:?} stands in {other:?} at {:?}", at(&world, one), at(&world, other));
            }
        }
    }
}

/// A ring of one-cell structures of a team round the cell 60, 60.
fn ring(world: &mut SimWorld, team: Team) {
    for (x, y) in [(59, 59), (60, 59), (61, 59), (59, 60), (61, 60), (59, 61), (60, 61), (61, 61)] {
        build(world, "wall", team, x, y);
    }
}

#[test]
fn a_tank_walled_in_by_the_enemy_does_not_drive_over_the_walls() {
    let mut world = test_world();
    ring(&mut world, Team::Red);
    let tank = tank(&mut world, middle(60, 60));
    world.advance_tick(&[SimCommand::Move { units: vec![tank], goal: point(3_000, 1_210) }]);
    for _ in 0..100 {
        world.advance_tick(&[]);
        assert_eq!(cell(&world, tank), (60, 60));
    }
}

#[test]
fn a_tank_left_idle_among_its_own_walls_stays_there() {
    let mut world = test_world();
    ring(&mut world, Team::Blue);
    let tank = tank(&mut world, middle(60, 60));
    run(&mut world, 200);
    assert_eq!(cell(&world, tank), (60, 60));
}

#[test]
fn an_engineer_and_a_tank_shut_in_get_out_to_build_and_to_attack() {
    let mut world = test_world();
    ring(&mut world, Team::Blue);
    let blueprint = id(&world, "t1_engineer");
    let engineer = world.spawn_mobile(blueprint, Team::Blue, middle(60, 60));
    let generator = id(&world, "power_generator");
    world.advance_tick(&[SimCommand::Build { units: vec![engineer], blueprint: generator, cell_x: 90, cell_y: 60, queued: false }]);
    run(&mut world, 600);
    assert!(world.occupancy.contains_key(&(60 * world.terrain.cells_per_side() as u32 + 90)), "the generator was never begun: the engineer is at {:?}", at(&world, engineer));

    let mut world = test_world();
    ring(&mut world, Team::Blue);
    let target = build(&mut world, "power_generator", Team::Red, 110, 60);
    let tank = tank(&mut world, middle(60, 60));
    world.advance_tick(&[SimCommand::Attack { units: vec![tank], target }]);
    run(&mut world, 900);
    assert!(world.unit_entity(target).is_none() || cell(&world, tank).0 > 70, "the tank is at {:?}", at(&world, tank));
}

#[test]
fn a_factory_with_structures_all_round_it_still_gets_its_units_out() {
    let mut world = test_world();
    let factory = build(&mut world, "land_factory_t1", Team::Blue, 50, 50);
    for x in 49..=54 {
        for y in 49..=54 {
            if x == 49 || x == 54 || y == 49 || y == 54 {
                build(&mut world, "power_generator", Team::Blue, x, y);
            }
        }
    }
    let rally = point(1_700, 1_040);
    world.advance_tick(&[SimCommand::SetRally { factory, point: rally }, SimCommand::QueueUnit { factory, blueprint: id(&world, "t1_medium_tank"), count: 3 }]);
    run(&mut world, 2_000);
    let tanks = mobile(&world);
    assert_eq!(tanks.len(), 3);
    for unit in tanks {
        assert!(near(at(&world, unit), rally, 120), "tank {unit:?} is at {:?}", at(&world, unit));
    }
}

#[test]
fn a_t4_unit_hemmed_in_by_its_own_base_gets_out() {
    let mut world = test_world();
    let blueprint = id(&world, "cleaver");
    let walker = world.spawn_mobile(blueprint, Team::Blue, middle(60, 60));
    for near in 57..=63 {
        for (x, y) in [(near, 57), (near, 63), (57, near), (63, near)] {
            if world.can_place(id(&world, "power_generator"), x, y) {
                build(&mut world, "power_generator", Team::Blue, x, y);
            }
        }
    }
    let goal = point(2_500, 1_210);
    world.advance_tick(&[SimCommand::Move { units: vec![walker], goal }]);
    run(&mut world, 900);
    assert!(near(at(&world, walker), goal, 200), "it is at {:?}", at(&world, walker));
}

/// Bases packed at random, with a tank in every kind of gap they leave: each tank must reach
/// where it is sent, whatever is built round it.
#[test]
fn no_tank_is_stuck_anywhere_in_forty_bases_packed_at_random() {
    for seed in 0..40u64 {
        let mut world = test_world();
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) + 1;
        let mut random = |below: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % below
        };
        for index in 0..110 {
            let key = if index < 8 { "land_factory_t1" } else { "power_generator" };
            let (x, y) = (50 + random(18) as u32, 50 + random(18) as u32);
            if world.can_place(id(&world, key), x, y) {
                build(&mut world, key, Team::Blue, x, y);
            }
        }
        let mut tanks = Vec::new();
        for _ in 0..200 {
            let (x, y) = (50 + random(20) as u32, 50 + random(20) as u32);
            if tanks.len() < 15 && world.terrain.cell_is_open(x, y) {
                tanks.push(tank(&mut world, middle(x as i32, y as i32)));
            }
        }
        // Just beside the base, on one side or another.
        let goal = [point(1_600, 1_200), point(1_200, 1_600), point(800, 1_200), point(1_200, 800)][seed as usize % 4];
        world.advance_tick(&[SimCommand::Move { units: tanks.clone(), goal }]);
        run(&mut world, 700);
        for unit in tanks {
            assert!(near(at(&world, unit), goal, 200), "base {seed}: tank {unit:?} is at {:?}, cell {:?}, not {goal:?}", at(&world, unit), cell(&world, unit));
        }
    }
}
