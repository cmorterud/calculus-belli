//! Units that mean to go somewhere get there, or stop: found by watching whole matches for units
//! that did neither (`sim_core::stuck`, 2026-12-31).

use sim_core::math::fp::{fp_int, Vec2Fp};
use sim_core::math::rect::RectFp;
use sim_core::sim::blueprints::BlueprintId;
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{Builder, Flight, Order, OrderKind, Position, SimId, Team, Transport, Turning};
use sim_core::sim::config::{SimConfig, TerrainStyle};
use sim_core::sim::world::SimWorld;
use sim_core::stuck::StuckWatch;

const CELL: i32 = 20;

fn test_world() -> SimWorld {
    SimWorld::new(SimConfig { map_units: 5_120, terrain: TerrainStyle::Flat, ..SimConfig::default() }, 1)
}

fn id(world: &SimWorld, key: &str) -> BlueprintId {
    world.blueprints.id(key)
}

fn point(x: i32, y: i32) -> Vec2Fp {
    Vec2Fp::new(fp_int(x), fp_int(y))
}

fn at(world: &SimWorld, unit: SimId) -> Vec2Fp {
    world.ecs.get::<&Position>(world.unit_entity(unit).unwrap()).unwrap().0.xy()
}

fn near(a: Vec2Fp, b: Vec2Fp, reach: i32) -> bool {
    a.distance_squared(&b) < i64::from(reach).pow(2)
}

fn idle(world: &SimWorld, unit: SimId) -> bool {
    world.ecs.get::<&Order>(world.unit_entity(unit).unwrap()).unwrap().kind == OrderKind::Idle
}

fn run(world: &mut SimWorld, ticks: u32) {
    for _ in 0..ticks {
        world.advance_tick(&[]);
    }
}

#[test]
fn aircraft_land_wherever_their_spot_lies_from_the_way_they_fly() {
    for key in ["t2_gunship", "t3_heavy_gunship", "t1_bomber", "t1_interceptor"] {
        // Flying east at full speed, told to go to a spot abeam or behind, near or far.
        for (ahead, aside) in [(0, 60), (0, 100), (0, 140), (0, 190), (60, 60), (60, 120), (-60, 60), (-100, 150), (0, -120), (120, -90)] {
            let mut world = test_world();
            let blueprint = id(&world, key);
            let plane = world.spawn_mobile(blueprint, Team::Blue, point(1_000, 2_500));
            world.advance_tick(&[SimCommand::Move { units: vec![plane], goal: point(4_500, 2_500) }]);
            run(&mut world, 80);
            let goal = at(&world, plane) + point(ahead, aside);
            world.advance_tick(&[SimCommand::Move { units: vec![plane], goal }]);
            run(&mut world, 500);
            let flight = *world.ecs.get::<&Flight>(world.unit_entity(plane).unwrap()).unwrap();
            assert!(idle(&world, plane) && flight.speed == fp_int(0) && flight.altitude == fp_int(0), "{key} sent {ahead}, {aside} still flies at {} of {:?}", flight.speed, flight.spot);
            assert!(near(at(&world, plane), goal, 60), "{key} sent {ahead}, {aside} landed at {:?}, not {goal:?}", at(&world, plane));
        }
    }
}

/// A group whose places at the goal lie behind and among structures: every tank ends up standing at
/// its place, or near the goal at least, and none is still at it long after.
#[test]
fn a_group_sent_among_structures_settles() {
    for attack in [false, true] {
        for (goal_x, goal_y) in [(64, 64), (60, 72), (72, 58)] {
            let mut world = test_world();
            // Rows of structures with lanes two cells wide between them, closed at one end.
            for row in 0..5 {
                for column in 0..9 {
                    let blueprint = id(&world, "power_generator");
                    let _ = world.spawn_finished_structure(blueprint, Team::Blue, 58 + column, 58 + row * 3);
                }
                let blueprint = id(&world, "wall");
                for depth in 1..3 {
                    let _ = world.spawn_finished_structure(blueprint, Team::Blue, 66, 58 + row * 3 + depth);
                }
            }
            let blueprint = id(&world, "t1_medium_tank");
            let tanks: Vec<SimId> = (0..24).map(|index| world.spawn_mobile(blueprint, Team::Blue, point(600 + index % 6 * 30, 2_000 + index / 6 * 30))).collect();
            let goal = point(goal_x * CELL + 10, goal_y * CELL + 10);
            world.advance_tick(&[if attack { SimCommand::AttackMove { units: tanks.clone(), goal } } else { SimCommand::Move { units: tanks.clone(), goal } }]);
            run(&mut world, 900);
            for tank in tanks {
                assert!(idle(&world, tank), "tank {tank:?} is still going at {:?}, for {goal:?}", at(&world, tank));
                assert!(near(at(&world, tank), goal, 300), "tank {tank:?} stopped at {:?}, far from {goal:?}", at(&world, tank));
            }
        }
    }
}

/// Sent into a lake, a group's places are all moved to its shore, further from the goal than where
/// it leaves its route: it went back and forth between the two for minutes.
#[test]
fn a_group_whose_places_are_moved_far_from_the_goal_settles() {
    let mut world = test_world();
    // A solid block of structures over the goal, whose edge is as far as the shore was.
    for x in 0..26 {
        for y in 0..26 {
            let blueprint = id(&world, "wall");
            let _ = world.spawn_finished_structure(blueprint, Team::Blue, 80 + x, 80 + y);
        }
    }
    let blueprint = id(&world, "t1_medium_tank");
    let tanks: Vec<SimId> = (0..12).map(|index| world.spawn_mobile(blueprint, Team::Blue, point(800 + index % 4 * 30, 1_500 + index / 4 * 30))).collect();
    let goal = point(91 * CELL, 93 * CELL);
    world.advance_tick(&[SimCommand::Move { units: tanks.clone(), goal }]);
    run(&mut world, 900);
    for tank in tanks {
        assert!(idle(&world, tank), "tank {tank:?} is still going at {:?}", at(&world, tank));
    }
}

/// Ground strewn with single closed cells, as lines of cliff aslant leave it: an engineer on
/// Scattered Isles took a way past the corners of two for clear, and stood against them for good.
#[test]
fn units_get_through_ground_strewn_with_closed_cells() {
    for seed in 0..12u64 {
        let mut world = test_world();
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) + 1;
        let mut random = |below: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % below
        };
        for _ in 0..700 {
            let corner = point((60 + random(60) as i32) * CELL, (60 + random(60) as i32) * CELL);
            world.add_box_obstacle(RectFp::new(corner + point(1, 1), corner + point(CELL - 1, CELL - 1)));
        }
        world.prepare_map();
        let blueprint = id(&world, "t1_engineer");
        let sent: Vec<(SimId, Vec2Fp)> = (0..20)
            .map(|index| {
                let start = point(1_250 + random(1_100) as i32, 1_100);
                let unit = world.spawn_mobile(blueprint, Team::Blue, start);
                (unit, point(1_210 + index * 55, 2_600))
            })
            .collect();
        let orders: Vec<SimCommand> = sent.iter().map(|&(unit, goal)| SimCommand::Move { units: vec![unit], goal }).collect();
        world.advance_tick(&orders);
        run(&mut world, 900);
        for (unit, goal) in sent {
            assert!(near(at(&world, unit), goal, 60), "ground {seed}: {unit:?} is at {:?}, not {goal:?}", at(&world, unit));
        }
    }
}

/// While the leader waits for one still on its way, the rest stand at their places.
#[test]
fn a_formation_that_waits_stands_still() {
    let mut world = test_world();
    let blueprint = id(&world, "t1_medium_tank");
    let tanks: Vec<SimId> = (0..6).map(|index| world.spawn_mobile(blueprint, Team::Blue, point(1_000 + index % 3 * 40, 1_000 + index / 3 * 40))).collect();
    let artillery = id(&world, "t3_mobile_artillery");
    let late = world.spawn_mobile(artillery, Team::Blue, point(4_000, 4_500));
    world.advance_tick(&[SimCommand::Move { units: vec![late], goal: point(1_100, 1_100) }]);
    let group: Vec<SimId> = tanks.iter().copied().chain([late]).collect();
    world.advance_tick(&[SimCommand::FormationMove { units: group, goal: point(4_000, 1_000), attack: false, queued: true }]);
    let stance = |world: &SimWorld| -> Vec<_> { tanks.iter().map(|&tank| (at(world, tank), world.ecs.get::<&Turning>(world.unit_entity(tank).unwrap()).unwrap().facing)).collect() };
    let (mut last, mut still, mut longest) = (stance(&world), 0, 0);
    let mut watch = StuckWatch::default();
    for _ in 0..400 {
        run(&mut world, 1);
        let now = stance(&world);
        still = if now.iter().zip(&last).all(|(now, last)| now.1 == last.1 && near(now.0, last.0, 1)) { still + 1 } else { 0 };
        longest = longest.max(still);
        last = now;
        watch.check(&world);
    }
    // They have an order and get nowhere, which is what the watch is for; the last one is on its way.
    assert!(tanks.iter().all(|tank| watch.found.iter().any(|stuck| stuck.unit == *tank)));
    assert!(!watch.found.iter().any(|stuck| stuck.unit == late));
    assert!(!idle(&world, late), "the last one is still on its way");
    assert!(longest >= 100, "they stood still for {longest} ticks at most");
}

/// A group on an attack-move halts for a fight, but not for good for one member whose missiles are
/// all shot down: a whole fleet did in the campaign.
#[test]
fn a_group_goes_on_from_a_fight_that_does_no_harm() {
    let mut world = test_world();
    world.config.fog_of_war = false;
    let (guard, target) = (id(&world, "tactical_missile_defense"), id(&world, "mass_storage"));
    for cell_y in [124, 132] {
        world.spawn_finished_structure(guard, Team::Red, 200, cell_y).expect("room");
    }
    let target = world.spawn_finished_structure(target, Team::Red, 196, 128).expect("room");
    let (tank, launcher) = (id(&world, "t1_medium_tank"), id(&world, "t2_mobile_missile_launcher"));
    let mut group: Vec<SimId> = (0..5).map(|index| world.spawn_mobile(tank, Team::Blue, point(1_000 + index * 40, 2_560))).collect();
    group.push(world.spawn_mobile(launcher, Team::Blue, point(1_000, 2_620)));
    world.advance_tick(&[SimCommand::FormationMove { units: group, goal: point(3_900, 2_560), attack: true, queued: false }]);
    run(&mut world, 2_500);
    assert!(world.unit_entity(target).is_none(), "the tanks never came to the target");
}

/// An attack on a structure out of reach from the nearest spot it can walk to, and a build there, end.
#[test]
fn orders_out_of_reach_for_good_are_let_go() {
    let mut world = test_world();
    let target = id(&world, "power_generator");
    let target = world.spawn_finished_structure(target, Team::Red, 128, 128).unwrap();
    // Cliffs all round it, far wider than any reach here.
    world.add_box_obstacle(RectFp::new(point(1_600, 1_600), point(3_600, 2_559)));
    world.add_box_obstacle(RectFp::new(point(1_600, 2_581), point(3_600, 3_600)));
    world.add_box_obstacle(RectFp::new(point(1_600, 2_500), point(2_559, 2_600)));
    world.add_box_obstacle(RectFp::new(point(2_581, 2_500), point(3_600, 2_600)));
    world.prepare_map();
    let blueprint = id(&world, "t1_medium_tank");
    let tanks: Vec<SimId> = (0..4).map(|index| world.spawn_mobile(blueprint, Team::Blue, point(1_000, 2_400 + index * 40))).collect();
    let blueprint = id(&world, "t1_engineer");
    let engineer = world.spawn_mobile(blueprint, Team::Blue, point(1_200, 2_000));
    let generator = id(&world, "power_generator");
    world.advance_tick(&[SimCommand::Attack { units: tanks.clone(), target }, SimCommand::Build { units: vec![engineer], blueprint: generator, cell_x: 110, cell_y: 100, queued: false }]);
    run(&mut world, 600);
    for tank in tanks {
        assert!(idle(&world, tank), "tank {tank:?} is still at it, at {:?}", at(&world, tank));
    }
    let builder = world.ecs.get::<&Builder>(world.unit_entity(engineer).unwrap()).unwrap().tasks.len();
    assert!(idle(&world, engineer) && builder == 0, "the engineer is still at it, at {:?}", at(&world, engineer));
}

/// Two parties on either side of a chasm: the transport comes for each.
#[test]
fn a_transport_comes_for_those_who_cannot_get_to_it() {
    let mut world = test_world();
    world.add_box_obstacle(RectFp::new(point(1_800, 0), point(3_300, 5_119)));
    world.prepare_map();
    let blueprint = id(&world, "t1_light_walker");
    let walkers: Vec<SimId> = [(1_500, 2_500), (1_500, 2_600), (3_600, 2_500), (3_600, 2_600)].into_iter().map(|(x, y)| world.spawn_mobile(blueprint, Team::Blue, point(x, y))).collect();
    let blueprint = id(&world, "t1_light_transport");
    let transport = world.spawn_mobile(blueprint, Team::Blue, point(1_000, 1_000));
    world.advance_tick(&[SimCommand::Load { units: walkers, transport }]);
    run(&mut world, 1_200);
    let aboard = world.ecs.get::<&Transport>(world.unit_entity(transport).unwrap()).unwrap().cargo.len();
    assert_eq!(aboard, 4, "the transport is at {:?}", at(&world, transport));
}

#[test]
fn a_plane_on_an_attack_move_to_a_spot_beside_it_lands_there() {
    for key in ["t1_bomber", "t2_gunship", "t3_heavy_gunship"] {
        for (ahead, aside) in [(0, 60), (40, 100), (0, 125), (0, 190), (-60, 110), (60, -120)] {
            let mut world = test_world();
            let blueprint = id(&world, key);
            let plane = world.spawn_mobile(blueprint, Team::Blue, point(1_000, 2_500));
            world.advance_tick(&[SimCommand::Move { units: vec![plane], goal: point(4_500, 2_500) }]);
            run(&mut world, 80);
            let goal = at(&world, plane) + point(ahead, aside);
            world.advance_tick(&[SimCommand::AttackMove { units: vec![plane], goal }]);
            run(&mut world, 500);
            let flight = *world.ecs.get::<&Flight>(world.unit_entity(plane).unwrap()).unwrap();
            assert!(idle(&world, plane) && flight.speed == fp_int(0), "{key} sent {ahead}, {aside} still flies at {}", flight.speed);
            // With another place to go to after it, it goes on there.
            world.advance_tick(&[SimCommand::Move { units: vec![plane], goal: point(1_000, 2_500) }]);
            run(&mut world, 80);
            let goal = at(&world, plane) - point(ahead, aside);
            world.advance_tick(&[SimCommand::AttackMove { units: vec![plane], goal }]);
            world.advance_tick(&[SimCommand::QueueMove { units: vec![plane], goal: point(3_000, 4_000), attack: false }]);
            run(&mut world, 700);
            assert!(near(at(&world, plane), point(3_000, 4_000), 150), "{key} sent {ahead}, {aside} never went on");
        }
    }
}

/// By this wall on Hoarfrost Sound the route led over a sector's border at the wrong end, and
/// back, and a tank, turning too wide for that, went round there for good.
#[test]
fn a_tank_gets_away_from_the_wall_it_went_round_at_on_hoarfrost_sound() {
    use sim_core::sim::maps::bundled;
    use sim_core::sim::scenario::MapSource;
    let map = MapSource::Map(std::sync::Arc::new(bundled("hoarfrost_sound").expect("a bundled map")));
    let mut world = map.scenario(1).world;
    let across = |x, y| point(world.config.map_units - x, world.config.map_units - y);
    let sent = [(point(9_200, 2_590), point(10_622, 13_858)), (across(9_200, 2_590), across(10_622, 13_858))];
    let blueprint = id(&world, "t1_medium_tank");
    for (start, goal) in sent {
        let tank = world.spawn_mobile(blueprint, Team::Blue, start);
        world.advance_tick(&[SimCommand::Move { units: vec![tank], goal }]);
        run(&mut world, 300);
        assert!(!near(at(&world, tank), start, 1_000), "it is still at {:?}", at(&world, tank));
    }
}
