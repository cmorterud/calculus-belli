//! The Hard AI (GAME_SPECIFICATION.md §17.1): it beats Normal by the same rules, keeps its
//! commander out of a strategic missile's blast, and sets out with an ally's attack.

use std::sync::Arc;

use sim_core::ai::{advance_ai_vs_ai, AiBrain, Difficulty};
use sim_core::ai_strategy::Strategy;
use sim_core::math::fp::{fp_int, wide_mul, Vec2Fp};
use sim_core::sim::commands::SimCommand;
use sim_core::sim::components::{Launcher, PlayerId, Team};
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
