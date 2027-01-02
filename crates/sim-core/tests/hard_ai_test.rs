//! The Hard AI (GAME_SPECIFICATION.md §17.1): it beats Normal by the same rules, keeps its
//! commander out of a strategic missile's blast, sets out with an ally's attack, guards against
//! enemy T4 units, and sends its own siege units with an escort.

use std::sync::Arc;

use sim_core::ai::{advance_ai_vs_ai, AiBrain, Difficulty};
use sim_core::ai_strategy::Strategy;
use sim_core::math::fp::{fp_int, wide_mul, Vec2Fp};
use sim_core::sim::commands::SimCommand;
use sim_core::sim::blueprints::Res;
use sim_core::sim::components::{Blueprinted, Construction, Launcher, PlayerId, SimId, Team, UnitStats};
use sim_core::sim::maps::{bundled, saddleback};
use sim_core::sim::scenario::{self, MapSource};
use sim_core::sim::world::{MatchResult, SimWorld};

fn brain(world: &SimWorld, player: PlayerId, seed: u64, difficulty: Difficulty) -> AiBrain {
    AiBrain::for_player(world, player, seed, difficulty, Strategy::balanced())
}

/// Eight matches, four seeds on each of two maps, of which Hard wins six or more. Two even sides
/// would mostly draw; Hard won 36 of 40 over five maps like them when it was written (2026-12-22). It takes
/// each side in turn, though the maps are turned about and a match swapped is the same match.
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn hard_beats_normal() {
    let matches: Vec<_> = ["saddleback", "caldera"].into_iter().flat_map(|map| (1..=4).map(move |seed| (map, seed, if seed % 2 == 0 { Team::Blue } else { Team::Red }))).collect();
    let playing: Vec<_> = matches
        .into_iter()
        .map(|(map, seed, hard)| {
            std::thread::spawn(move || {
                let mut world = MapSource::Map(Arc::new(bundled(map).expect("a bundled map"))).scenario(seed).world;
                let mut brains: Vec<AiBrain> = (0..world.players.len())
                    .map(|player| brain(&world, PlayerId(player as u8), seed, if world.players[player] == hard { Difficulty::Hard } else { Difficulty::Normal }))
                    .collect();
                while world.current_tick < 45_000 && world.match_result.is_none() {
                    advance_ai_vs_ai(&mut world, &mut brains);
                }
                world.match_result == Some(MatchResult::Winner(hard))
            })
        })
        .collect();
    let won = playing.into_iter().map(|playing| playing.join().expect("a match panicked")).filter(|&won| won).count();
    assert!(won >= 6, "Hard won only {won} of 8 against Normal");
}

#[test]
fn hard_moves_its_commander_off_when_a_strategic_missile_is_launched() {
    let mut world = scenario::skirmish(3).world;
    let home = world.start_of(PlayerId(0));
    let away = world.start_of(PlayerId(1));
    let commander = world.commanders[0].expect("Blue's commander");
    let flees = |world: &SimWorld, difficulty: Difficulty| {
        brain(world, PlayerId(0), 3, difficulty).think(world).iter().rev().find_map(|command| match command {
            SimCommand::Move { units, goal } if units == &vec![commander] => Some(*goal),
            _ => None,
        })
    };
    assert_eq!(flees(&world, Difficulty::Hard), None, "it stays at work with nothing in the air");
    let silo = world.blueprints.id("strategic_missile_launcher");
    let cell = |at: Vec2Fp| ((at.x.to_num::<i32>() / sim_core::sim::config::TERRAIN_CELL_UNITS) as u32, (at.y.to_num::<i32>() / sim_core::sim::config::TERRAIN_CELL_UNITS) as u32);
    let (x, y) = cell(away);
    let spot = (0..40).flat_map(|dy| (0..40).map(move |dx| (x.saturating_sub(20) + dx, y.saturating_sub(20) + dy))).find(|&(x, y)| world.can_place(silo, x, y)).expect("room for a launcher");
    let silo = world.spawn_finished_structure(silo, Team::Red, spot.0, spot.1).expect("room for a launcher");
    let entity = world.unit_entity(silo).expect("the launcher");
    world.ecs.get::<&mut Launcher>(entity).expect("a launcher").stock = 1;
    world.advance_tick(&[SimCommand::AttackGround { units: vec![silo], point: home }]);
    for _ in 0..200 {
        if flees(&world, Difficulty::Hard).is_some() {
            break;
        }
        world.advance_tick(&[]);
    }
    while !world.current_tick.is_multiple_of(10) {
        world.advance_tick(&[]);
    }
    let goal = flees(&world, Difficulty::Hard).expect("its commander leaves");
    // Outside the 800 of the blast, from where it stands and from where the missile is going.
    assert!(goal.distance_squared(&home) > wide_mul(fp_int(800), fp_int(800)), "it leaves the blast: {goal:?} from {home:?}");
    assert_eq!(flees(&world, Difficulty::Normal), None, "Normal stays where it is");
}

#[test]
fn hard_sets_out_with_an_allys_attack() {
    let map = MapSource::Map(Arc::new(saddleback()));
    let mut world = map.scenario_teams(1, 2).expect("Saddleback holds four players").world;
    let blues: Vec<PlayerId> = world.players_of(Team::Blue).collect();
    let (me, ally) = (blues[0], blues[1]);
    let goal = world.start_of(world.players_of(Team::Red).next().expect("an enemy"));
    let tank = world.blueprints.id("t2_heavy_tank");
    let mut squad = |player: PlayerId, count: i32| -> Vec<_> {
        let start = world.start_of(player);
        (0..count).map(|index| world.spawn_mobile_for(tank, player, Vec2Fp::new(start.x + fp_int(200 + index % 5 * 40), start.y + fp_int(200 + index / 5 * 40)))).collect()
    };
    // Too few for a wave of its own.
    let mine = squad(me, 7);
    let theirs = squad(ally, 15);
    let sets_out = |world: &SimWorld, difficulty: Difficulty| {
        brain(world, me, 1, difficulty).think(world).iter().any(|command| matches!(command, SimCommand::AttackMove { units, .. } if units.contains(&mine[0])))
    };
    assert!(!sets_out(&world, Difficulty::Hard), "seven tanks wait while nobody attacks");
    world.advance_tick(&[SimCommand::AttackMove { units: theirs, goal }]);
    while !world.current_tick.is_multiple_of(10) {
        world.advance_tick(&[]);
    }
    assert!(sets_out(&world, Difficulty::Hard), "and go with their ally's fifteen");
    assert!(!sets_out(&world, Difficulty::Normal), "where Normal's wait for a wave of their own");
}

/// Blue's Garrison against Red's Breakers on Twin Passes, Blue with the income by which it keeps a guard.
fn against_the_breakers() -> SimWorld {
    let map = MapSource::Map(Arc::new(bundled("twin_passes").expect("a bundled map")));
    let mut world = map.scenario(1).world;
    let faction = |key: &str| world.blueprints.find_faction(key).expect("a faction");
    let factions = [faction("garrison"), faction("breakers")];
    world = map.scenario(1).with_team_factions(factions).world;
    world.economies[0].mass_income = Res::from_num(30);
    world
}

/// `count` of a kind for a player, in rows of five from `at`.
fn squad(world: &mut SimWorld, key: &str, player: PlayerId, count: i32, at: Vec2Fp) -> Vec<SimId> {
    let kind = world.blueprints.id(key);
    (0..count).map(|index| world.spawn_mobile_for(kind, player, Vec2Fp::new(at.x + fp_int(index % 5 * 40), at.y + fp_int(index / 5 * 40)))).collect()
}

/// An enemy Courser near its base has every Heavy Gunship at once. With none in sight they wait at
/// home, and Normal's go for buildings as before.
#[test]
fn hard_keeps_gunships_home_for_an_enemy_t4_unit() {
    let mut world = against_the_breakers();
    let home = world.start_of(PlayerId(0));
    let gunships = squad(&mut world, "t3_heavy_gunship", PlayerId(0), 6, Vec2Fp::new(home.x, home.y - fp_int(1_500)));
    let sent = |world: &SimWorld, difficulty: Difficulty| {
        brain(world, PlayerId(0), 1, difficulty).think(world).into_iter().find(|command| matches!(command, SimCommand::Attack { units, .. } | SimCommand::AttackMove { units, .. } if units.contains(&gunships[0])))
    };
    assert_eq!(sent(&world, Difficulty::Hard), None, "the guard waits at home");
    assert!(sent(&world, Difficulty::Normal).is_some(), "where Normal's attack");
    let courser = squad(&mut world, "courser", PlayerId(1), 1, Vec2Fp::new(home.x + fp_int(500), home.y))[0];
    for _ in 0..10 {
        world.advance_tick(&[]);
    }
    world.economies[0].mass_income = Res::from_num(30);
    match sent(&world, Difficulty::Hard) {
        Some(SimCommand::Attack { units, target }) => assert!(target == courser && units.len() == gunships.len(), "all of them, at the Courser"),
        other => panic!("they go for the Courser: {other:?}"),
    }
}

/// A Rampart waits for an escort, then goes with it, and stops where it can just reach its target.
/// So does a Drophammer, which is slower than the army it would otherwise trail behind.
#[test]
fn hard_sends_a_slow_t4_unit_with_an_escort_to_where_it_can_just_reach() {
    for key in ["rampart", "drophammer"] {
        goes_with_an_escort(key);
    }
}

fn goes_with_an_escort(key: &str) {
    let mut world = against_the_breakers();
    let (home, target) = (world.start_of(PlayerId(0)), world.start_of(PlayerId(1)));
    let giant = squad(&mut world, key, PlayerId(0), 1, Vec2Fp::new(home.x + fp_int(300), home.y))[0];
    world.current_tick = 9_000;
    let sent = |world: &SimWorld| {
        brain(world, PlayerId(0), 1, Difficulty::Hard).think(world).into_iter().find_map(|command| match command {
            SimCommand::AttackMove { units, goal } | SimCommand::FormationMove { units, goal, .. } if units.contains(&giant) => Some((units.len(), goal)),
            _ => None,
        })
    };
    squad(&mut world, "t2_heavy_tank", PlayerId(0), 10, Vec2Fp::new(home.x + fp_int(200), home.y + fp_int(300)));
    assert_eq!(sent(&world), None, "{key}: ten tanks are too few");
    squad(&mut world, "t2_heavy_tank", PlayerId(0), 10, Vec2Fp::new(home.x + fp_int(200), home.y + fp_int(600)));
    let (units, goal) = sent(&world).expect("twenty are enough");
    assert_eq!(units, 21, "{key}: all of them go with it");
    let reach = world.blueprints.get(world.blueprints.id(key)).weapon.expect("armed").range;
    let off = goal.distance_squared(&target);
    assert!(off < wide_mul(reach, reach) && off > wide_mul(reach / fp_int(2), reach / fp_int(2)), "{key}: it stops within reach, not on top of its target");
}

/// Two Hard AIs for the first ten minutes on Stillwater, on four seeds. Their builders finish what
/// they help with and are then free: helping never ends at a factory or a silo, and late in a match
/// all of them stood at one. And they go on making every T1 land unit once enemy aircraft are about.
/// Each of these matches has two to four after that; on Saddleback, with fewer aircraft, whether one
/// has any turns on small things.
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn hard_frees_its_builders_and_makes_every_t1_unit() {
    let playing: Vec<_> = (1..=4)
        .map(|seed| {
            std::thread::spawn(move || {
                let mut world = MapSource::Map(Arc::new(bundled("stillwater").expect("a bundled map"))).scenario(seed).world;
                let mut brains = [0, 1].map(|player| brain(&world, PlayerId(player), seed, Difficulty::Hard));
                let (anti_air, artillery) = (world.blueprints.id("t1_mobile_aa"), world.blueprints.id("t1_light_artillery"));
                let (mut finish, mut assist, mut air_seen, mut artillery_after) = (0, 0, false, 0);
                for _ in 0..6_000 {
                    for command in advance_ai_vs_ai(&mut world, &mut brains) {
                        match command {
                            SimCommand::Finish { .. } => finish += 1,
                            SimCommand::Assist { .. } => assist += 1,
                            SimCommand::QueueUnit { blueprint, .. } => {
                                air_seen |= blueprint == anti_air;
                                artillery_after += usize::from(air_seen && blueprint == artillery);
                            }
                            _ => {}
                        }
                    }
                }
                assert!(finish > 0 && assist == 0, "seed {seed}: {finish} orders to finish something, {assist} to help for good");
                artillery_after
            })
        })
        .collect();
    let artillery_after: Vec<usize> = playing.into_iter().map(|playing| playing.join().expect("a match failed")).collect();
    assert!(artillery_after.iter().sum::<usize>() >= 8, "only {artillery_after:?} Light Artillery once anti-air was wanted");
}

/// Most of its engineers' build rate goes on a T4 unit it has begun, the rest on other things, and
/// Normal's engineers go on as before.
#[test]
fn hard_puts_most_of_its_engineers_on_a_t4_unit_it_has_begun() {
    let mut world = against_the_breakers();
    let home = world.start_of(PlayerId(0));
    let factory = world.blueprints.id("land_factory_t3");
    let rampart = world.blueprints.id("rampart");
    let cell = (home.x.to_num::<i32>() / sim_core::sim::config::TERRAIN_CELL_UNITS, home.y.to_num::<i32>() / sim_core::sim::config::TERRAIN_CELL_UNITS);
    let mut place = |blueprint, finished: bool| {
        let (x, y) = (0..60).flat_map(|dy| (0..60).map(move |dx| (cell.0 - 30 + dx, cell.1 - 30 + dy))).map(|(x, y)| (x.max(0) as u32, y.max(0) as u32)).find(|&(x, y)| world.can_place(blueprint, x, y)).expect("room by its start");
        if finished { world.spawn_finished_structure(blueprint, Team::Blue, x, y) } else { world.spawn_site(blueprint, Team::Blue, x, y) }.expect("room by its start")
    };
    place(factory, true);
    let site = place(rampart, false);
    let engineers = squad(&mut world, "t3_engineer", PlayerId(0), 10, Vec2Fp::new(home.x + fp_int(200), home.y + fp_int(500)));
    let helping = |difficulty: Difficulty| {
        brain(&world, PlayerId(0), 1, difficulty).think(&world).iter().filter(|command| matches!(command, SimCommand::Finish { units, target } if *target == site && units.iter().all(|unit| engineers.contains(unit)))).count()
    };
    assert_eq!(helping(Difficulty::Hard), 8, "four fifths of ten");
    assert_eq!(helping(Difficulty::Normal), 0);
}

/// Hard finishes T4 units in time to use them: over 24 matches on Stillwater, twelve seeds with the
/// AIs started at once and 45 ticks late, 14 of the 48 sides or more have had one by the 27th
/// minute. Twelve matches alone swing too far: a change to what torpedoes hit took the first twelve
/// from 8 sides to 5, and 72 matches, at six starts, from 62 to 58 (2027-01-02). Of twelve matches
/// started 0 to 45 ticks late, 8 to 13 sides did; without the extra engineers and most of them put
/// to it, 0 to 5 did (2026-12-31). Fewer matches or an earlier minute do not tell the two apart: by
/// the 25th it is 1 to 9 against 0 to 4.
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn hard_finishes_t4_units() {
    let playing: Vec<_> = [0, 45]
        .into_iter()
        .flat_map(|late| (1..=12).map(move |seed| (late, seed)))
        .map(|(late, seed)| {
            std::thread::spawn(move || {
                let source = MapSource::Map(Arc::new(bundled("stillwater").expect("a bundled map")));
                let mut world = source.scenario(seed).world;
                let factions = ["garrison", "directorate"].map(|key| world.blueprints.find_faction(key).expect("a faction"));
                world = source.scenario(seed).with_team_factions(factions).world;
                let mut brains = [0, 1].map(|player| brain(&world, PlayerId(player), seed, Difficulty::Hard));
                let mut finished = [false; 2];
                for _ in 0..late {
                    world.advance_tick(&[]);
                }
                while world.current_tick < 16_200 && finished != [true; 2] && world.match_result.is_none() {
                    advance_ai_vs_ai(&mut world, &mut brains);
                    for &(_, entity) in &world.units {
                        let giant = world.ecs.get::<&Blueprinted>(entity).is_ok_and(|unit| world.blueprints.get(unit.0).field_built);
                        if giant && world.ecs.get::<&Construction>(entity).is_err() {
                            finished[world.ecs.get::<&UnitStats>(entity).expect("units have stats").team.index()] = true;
                        }
                    }
                }
                finished
            })
        })
        .collect();
    let finished: Vec<[bool; 2]> = playing.into_iter().map(|playing| playing.join().expect("a match failed")).collect();
    let sides = finished.iter().flatten().filter(|&&side| side).count();
    assert!(sides >= 14, "only {sides} sides had a T4 unit by minute 27: {finished:?}");
}
