//! The Expert AI (GAME_SPECIFICATION.md §17.1): it beats Hard by the same rules, scouts the enemy's
//! side, raids outlying extractors, arms before it upgrades when it sees a stronger army, and sends
//! its Strategic Bombers at the enemy commander all at once.

use std::sync::Arc;

use sim_core::ai::{advance_ai_vs_ai, AiBrain, Difficulty};
use sim_core::ai_strategy::Strategy;
use sim_core::math::fp::{fp_int, wide_mul, Vec2Fp};
use sim_core::sim::blueprints::Res;
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{PlayerId, SimId, Team};
use sim_core::sim::config::TERRAIN_CELL_UNITS;
use sim_core::sim::maps::bundled;
use sim_core::sim::scenario::MapSource;
use sim_core::sim::world::{MatchResult, SimWorld};

fn world_on(map: &str, seed: u64) -> SimWorld {
    MapSource::Map(Arc::new(bundled(map).expect("a bundled map"))).scenario(seed).world
}

/// What Blue, at this difficulty, orders in one turn.
fn orders(world: &SimWorld, difficulty: Difficulty) -> Vec<SimCommand> {
    AiBrain::for_player(world, PlayerId(0), 1, difficulty, Strategy::balanced()).think(world)
}

/// `count` of a kind for a player, in rows of five from `at`.
fn squad(world: &mut SimWorld, key: &str, player: PlayerId, count: i32, at: Vec2Fp) -> Vec<SimId> {
    let kind = world.blueprints.id(key);
    (0..count).map(|index| world.spawn_mobile_for(kind, player, Vec2Fp::new(at.x + fp_int(index % 5 * 40), at.y + fp_int(index / 5 * 40)))).collect()
}

/// To the next tick it decides on, and at least one on, so that it sees what was just put there.
fn to_its_turn(world: &mut SimWorld) {
    world.advance_tick(&[]);
    while !world.current_tick.is_multiple_of(10) {
        world.advance_tick(&[]);
    }
}

/// Eight matches, two seeds on each of four maps, of which Expert wins six or more. Two even sides
/// would mostly draw.
#[test]
#[cfg_attr(debug_assertions, ignore = "release only")]
fn expert_beats_hard() {
    let matches: Vec<_> = ["saddleback", "sunken_road", "whetstone", "hoarfrost_sound"].into_iter().flat_map(|map| (1..=2).map(move |seed| (map, seed, if seed % 2 == 0 { Team::Blue } else { Team::Red }))).collect();
    let playing: Vec<_> = matches
        .into_iter()
        .map(|(map, seed, expert)| {
            std::thread::spawn(move || {
                let mut world = world_on(map, seed);
                let mut brains: Vec<AiBrain> = (0..world.players.len())
                    .map(|player| AiBrain::for_player(&world, PlayerId(player as u8), seed, if world.players[player] == expert { Difficulty::Expert } else { Difficulty::Hard }, Strategy::balanced()))
                    .collect();
                while world.current_tick < 45_000 && world.match_result.is_none() {
                    advance_ai_vs_ai(&mut world, &mut brains);
                }
                world.match_result == Some(MatchResult::Winner(expert))
            })
        })
        .collect();
    let won = playing.into_iter().map(|playing| playing.join().expect("a match panicked")).filter(|&won| won).count();
    assert!(won >= 6, "Expert won only {won} of 8 against Hard");
}

#[test]
fn expert_sends_a_scout_round_the_enemys_side() {
    let mut world = world_on("saddleback", 1);
    let (home, away) = (world.start_of(PlayerId(0)), world.start_of(PlayerId(1)));
    let scout = squad(&mut world, "t1_air_scout", PlayerId(0), 1, home)[0];
    to_its_turn(&mut world);
    let round = |difficulty| {
        orders(&world, difficulty).into_iter().find_map(|command| match command {
            SimCommand::Patrol { units, points, .. } if units == [scout] => Some(points),
            _ => None,
        })
    };
    let points = round(Difficulty::Expert).expect("it flies a round");
    assert!(points.len() > 2 && points.contains(&away), "over the enemy's start among others: {points:?}");
    assert!(points.iter().all(|at| at.distance_squared(&away) <= at.distance_squared(&home)), "and only the enemy's side: {points:?}");
    assert_eq!(round(Difficulty::Hard), None, "Hard has no such order");
}

/// Eight Light Walkers go for an extractor far from the enemy's start, and not for one with more there
/// than they could beat.
#[test]
fn expert_raids_an_outlying_extractor_that_little_guards() {
    let mut world = world_on("saddleback", 1);
    let (home, away) = (world.start_of(PlayerId(0)), world.start_of(PlayerId(1)));
    let walkers = squad(&mut world, "t1_light_walker", PlayerId(0), 8, Vec2Fp::new(home.x + fp_int(200), home.y + fp_int(200)));
    to_its_turn(&mut world);
    let raid = |world: &SimWorld, difficulty| {
        orders(world, difficulty).into_iter().find_map(|command| match command {
            SimCommand::AttackMove { units, goal } if units.iter().all(|id| walkers.contains(id)) => Some(goal),
            _ => None,
        })
    };
    let goal = raid(&world, Difficulty::Expert).expect("they go");
    assert!(goal.distance_squared(&away) > wide_mul(fp_int(1_300), fp_int(1_300)) && goal.distance_squared(&away) < goal.distance_squared(&home), "to the enemy's side, clear of its start: {goal:?}");
    assert_eq!(raid(&world, Difficulty::Hard), None, "where Hard's wait for a wave");
    // Seen there, an army keeps them off.
    squad(&mut world, "t2_heavy_tank", PlayerId(1), 10, goal);
    squad(&mut world, "t3_spy_plane", PlayerId(0), 1, goal);
    to_its_turn(&mut world);
    assert_ne!(raid(&world, Difficulty::Expert), Some(goal), "not into ten Heavy Tanks");
}

/// It upgrades an extractor in peace, and arms instead once it sees an army it has nothing to match.
#[test]
fn expert_arms_before_it_upgrades_when_it_sees_a_stronger_army() {
    let mut world = world_on("saddleback", 1);
    let home = world.start_of(PlayerId(0));
    let cell = |at: Vec2Fp| (at.x.to_num::<i32>() / TERRAIN_CELL_UNITS, at.y.to_num::<i32>() / TERRAIN_CELL_UNITS);
    let here = cell(home);
    let deposit = world.deposits.iter().copied().min_by_key(|&(x, y)| (x as i32 - here.0).pow(2) + (y as i32 - here.1).pow(2)).expect("a deposit");
    let extractor = world.blueprints.id("mass_extractor");
    let extractor = world.spawn_finished_structure(extractor, Team::Blue, deposit.0, deposit.1).expect("room for an extractor");
    to_its_turn(&mut world);
    let upgrades = |world: &mut SimWorld, difficulty| {
        world.economies[0].mass_income = Res::from_num(4);
        world.economies[0].satisfaction = Res::ONE;
        orders(world, difficulty).iter().any(|command| matches!(command, SimCommand::Upgrade { units } if units == &[extractor]))
    };
    assert!(upgrades(&mut world, Difficulty::Expert), "it upgrades in peace");
    squad(&mut world, "t2_heavy_tank", PlayerId(1), 10, Vec2Fp::new(home.x + fp_int(400), home.y));
    to_its_turn(&mut world);
    assert!(!upgrades(&mut world, Difficulty::Expert), "and waits with ten Heavy Tanks in sight");
    assert!(upgrades(&mut world, Difficulty::Hard), "where Hard goes on");
}

/// Its bombers wait for the last of them, a spy plane finds the enemy commander, and they all go.
#[test]
fn expert_sends_its_bombers_at_the_enemy_commander_together() {
    let mut world = world_on("saddleback", 1);
    let (home, away) = (world.start_of(PlayerId(0)), world.start_of(PlayerId(1)));
    let commander = world.commanders[1].expect("Red's commander");
    let mut bombers = squad(&mut world, "t3_strategic_bomber", PlayerId(0), 3, home);
    let spy = squad(&mut world, "t3_spy_plane", PlayerId(0), 1, home)[0];
    to_its_turn(&mut world);
    let sent = |world: &SimWorld, units: &[SimId]| orders(world, Difficulty::Expert).iter().any(|command| matches!(command, SimCommand::Attack { units: going, target } if *target == commander && going == units));
    let spies = |world: &SimWorld| orders(world, Difficulty::Expert).iter().any(|command| matches!(command, SimCommand::Move { units, goal } if units == &[spy] && *goal == away));
    let busy = |world: &SimWorld, units: &[SimId]| orders(world, Difficulty::Expert).iter().any(|command| matches!(command, SimCommand::AttackMove { units: going, .. } | SimCommand::Attack { units: going, .. } if going.iter().any(|id| units.contains(id))));
    assert!(!busy(&world, &bombers) && !spies(&world), "three wait");
    bombers.extend(squad(&mut world, "t3_strategic_bomber", PlayerId(0), 1, Vec2Fp::new(home.x, home.y + fp_int(200))));
    to_its_turn(&mut world);
    assert!(!busy(&world, &bombers) && spies(&world), "with four, the spy plane looks for the commander first");
    squad(&mut world, "t3_spy_plane", PlayerId(0), 1, away);
    to_its_turn(&mut world);
    assert!(sent(&world, &bombers), "and all four go for it once it is seen");

    // One brain all through this time, which remembers that the strike failed: four more are then too few.
    let mut brain = AiBrain::for_player(&world, PlayerId(0), 1, Difficulty::Expert, Strategy::balanced());
    let strikes = |brain: &mut AiBrain, world: &SimWorld| brain.think(world).into_iter().filter(|command| matches!(command, SimCommand::Attack { target, .. } if *target == commander)).collect::<Vec<_>>();
    let strike = strikes(&mut brain, &world);
    assert!(!strike.is_empty(), "they go");
    world.advance_tick(&strike);
    to_its_turn(&mut world);
    assert!(strikes(&mut brain, &world).is_empty(), "already on their way");
    world.advance_tick(&[SimCommand::Stop { units: bombers.clone() }]);
    to_its_turn(&mut world);
    assert!(strikes(&mut brain, &world).is_empty(), "after one that failed, four are too few");
    bombers.extend(squad(&mut world, "t3_strategic_bomber", PlayerId(0), 2, home));
    to_its_turn(&mut world);
    assert!(!strikes(&mut brain, &world).is_empty(), "and six go");
}
