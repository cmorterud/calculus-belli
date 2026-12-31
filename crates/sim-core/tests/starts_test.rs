//! Choosing which of a map's starts each player takes (`MapSource::at_starts`).

use sim_core::ai::{ai_commands, AiBrain, Difficulty};
use sim_core::ai_strategy::Strategy;
use sim_core::replay::{MapRef, Replay, ReplayHeader};
use sim_core::sim::components::PlayerId;
use sim_core::sim::maps;
use sim_core::sim::world::SimWorld;

fn bundled(name: &str) -> MapRef {
    MapRef::Bundled { name: name.into() }
}

fn homes(world: &SimWorld) -> Vec<(i32, i32)> {
    (0..world.players.len()).map(|player| world.start_of(PlayerId(player as u8))).map(|at| (at.x.to_num(), at.y.to_num())).collect()
}

/// Naming the starts a map gives anyway changes nothing, on every map and for every number of
/// players: so a match set up with them is the same match.
#[test]
fn the_maps_own_starts_by_number_are_the_same_match() {
    let sizes = std::iter::once((MapRef::Skirmish, vec![1])).chain(maps::BUNDLED.into_iter().map(|name| (bundled(name), maps::team_sizes(name))));
    for (map, sizes) in sizes {
        for per_team in sizes {
            let usual = map.resolve(per_team).unwrap();
            let numbers = usual.starts_taken();
            assert_eq!(numbers.len(), per_team * 2, "{map:?} {per_team}v{per_team}: every player's start has a number");
            let named = map.resolve_at(per_team, &numbers).unwrap();
            assert_eq!(usual.scenario(3).world.compute_checksum(), named.scenario(3).world.compute_checksum(), "{map:?} {per_team}v{per_team}");
        }
    }
}

/// Each player's commander stands at the start chosen for them, whichever team they are on, and
/// even where the map does not use that start for so few.
#[test]
fn commanders_stand_where_they_were_put() {
    for (map, starts) in [
        (MapRef::Skirmish, vec![1, 2]),
        (MapRef::Skirmish, vec![2, 1]),
        (bundled("highland"), vec![6, 2]),
        (bundled("stillwater"), vec![1, 6, 5, 2]),
        (bundled("saltreach"), vec![12, 1, 11, 2, 10, 3, 9, 4, 8, 5, 7, 6]),
    ] {
        let source = map.resolve_at(starts.len() / 2, &starts).unwrap();
        assert_eq!(source.starts_taken(), starts, "{map:?}");
        let every = source.every_start();
        let world = source.scenario(1).world;
        let snapshot = world.snapshot();
        for (player, &number) in starts.iter().enumerate() {
            let start = every[usize::from(number) - 1];
            assert_eq!(world.start_of(PlayerId(player as u8)), start, "{map:?}: player {player}'s start");
            let commander = snapshot.units.iter().find(|unit| unit.owner == Some(PlayerId(player as u8))).expect("a commander");
            assert_eq!((commander.x, commander.y), (start.x.to_bits(), start.y.to_bits()), "{map:?}: player {player}'s commander");
        }
    }
}

#[test]
fn starts_that_cannot_be_are_refused() {
    let refused = |map: &MapRef, per_team, starts: &[u8]| map.resolve_at(per_team, starts).map(|_| ()).unwrap_err();
    assert!(refused(&bundled("highland"), 1, &[1, 7]).contains("no 7"));
    assert!(refused(&bundled("highland"), 1, &[0, 1]).contains("no 0"));
    assert!(refused(&bundled("highland"), 1, &[3, 3]).contains("two players at start 3"));
    assert!(refused(&bundled("highland"), 2, &[1, 2]).contains("2 starts for 4 players"));
    assert!(refused(&MapRef::Playtest, 1, &[1, 2]).contains("their own start"));
}

/// Teams mixed over the map: the AIs still build and fight, and the replay keeps where everyone
/// started, so that it plays the same.
#[test]
fn a_match_from_chosen_starts_plays_and_replays() {
    let (map, seed, starts) = (bundled("stillwater"), 4, vec![1, 6, 5, 2]);
    let mut world = map.resolve_at(2, &starts).unwrap().scenario(seed).world;
    assert_ne!(homes(&world), homes(&map.resolve(2).unwrap().scenario(seed).world));
    let header = Replay::header_for(&world, seed, map, 2, |slot| format!("AI {slot}"));
    let mut replay = Replay::new(ReplayHeader { starts, ..header });
    let mut brains: Vec<AiBrain> = (0..4).map(|player| AiBrain::for_player(&world, PlayerId(player), seed, Difficulty::Normal, Strategy::balanced())).collect();
    for _ in 0..1_500 {
        let commands = ai_commands(&world, &mut brains);
        replay.record(world.current_tick, &commands);
        world.advance_tick(&commands.into_iter().map(|given| given.command).collect::<Vec<_>>());
    }
    for player in 0..4 {
        assert!(world.snapshot().units.iter().filter(|unit| unit.owner == Some(PlayerId(player))).count() > 5, "AI {player} built from its start");
    }
    replay.finish(&world);
    let read = Replay::from_bytes(&replay.to_bytes()).unwrap();
    let mut again = read.scenario().unwrap().world;
    while again.current_tick < read.end.tick {
        let commands = read.sim_commands_at(again.current_tick);
        again.advance_tick(&commands);
    }
    assert_eq!(Some(again.compute_checksum()), read.end.checksum);
}
