//! A saved match opens as the match it was, and goes on as that match would have (src/save.rs):
//! the same orders from the AI and the campaign's script, and the same checksums, long after.

use sim_core::ai::{ai_commands, AiBrain, Difficulty};
use sim_core::ai_strategy::Strategy;
use sim_core::campaign::Director;
use sim_core::replay::MapRef;
use sim_core::save::{Moment, SaveError};
use sim_core::sim::commands::{PlayerCommand, SimCommand};
use sim_core::sim::components::{PlayerId, Team};

/// A match with every player an AI, as it begins.
fn ai_match(map: &MapRef, per_team: usize, seed: u64, difficulty: Difficulty) -> Moment {
    let world = map.resolve(per_team).unwrap().scenario(seed).with_fog_of_war(true).world;
    let brains = (0..world.players.len()).map(|player| AiBrain::for_player(&world, PlayerId(player as u8), seed, difficulty, Strategy::balanced())).collect();
    Moment { world, brains, director: None, pending: Vec::new() }
}

/// A campaign level as it begins, an AI playing the person's side.
fn level(id: &str) -> Moment {
    let index = sim_core::sim::campaign::position(id).unwrap();
    let world = MapRef::Campaign { id: id.into() }.resolve(1).unwrap().scenario(1).with_fog_of_war(true).world;
    let director = Director::new(index, &world);
    let brains = vec![AiBrain::for_player(&world, PlayerId(0), 1, Difficulty::Normal, Strategy::balanced())];
    Moment { world, brains, director: Some(director), pending: Vec::new() }
}

/// One tick, and the orders given for it.
fn step(moment: &mut Moment) -> Vec<PlayerCommand> {
    let mut given = ai_commands(&moment.world, &mut moment.brains);
    if let Some(director) = &mut moment.director {
        let enemy = moment.world.first_player(Team::Red);
        given.extend(director.think(&moment.world).into_iter().map(|command| PlayerCommand { player: enemy, command }));
    }
    let bare: Vec<SimCommand> = given.iter().map(|given| given.command.clone()).collect();
    moment.world.advance_tick(&bare);
    if let Some(director) = &mut moment.director {
        director.update(&moment.world);
    }
    given
}

/// Plays `start`'s match, saving and opening it at each of `saves`, and plays each opened match
/// beside it for `beside` ticks.
fn check(what: &str, start: impl Fn() -> Moment, saves: &[u32], beside: u32) {
    let fresh = start();
    let mut played = start();
    for &at in saves {
        while played.world.current_tick < at {
            step(&mut played);
        }
        let bytes = played.to_bytes().unwrap();
        let mut opened = Moment::from_bytes(&bytes, &fresh).unwrap_or_else(|error| panic!("{what} at {at}: {error}"));
        assert_eq!(opened.world.compute_checksum(), played.world.compute_checksum(), "{what} at {at}");
        assert!(opened.to_bytes().unwrap() == bytes, "{what} at {at}: an opened match saves as it was saved");
        println!("{what} at {at}: {} units, {} KB", played.world.units.len(), bytes.len() / 1024);
        for _ in 0..beside {
            if played.world.match_result.is_some() {
                break;
            }
            let tick = played.world.current_tick;
            assert_eq!(step(&mut opened), step(&mut played), "{what} saved at {at}: orders on tick {tick}");
            assert_eq!(opened.world.compute_checksum(), played.world.compute_checksum(), "{what} saved at {at}: after tick {tick}");
            assert_eq!(opened.director.as_ref().map(Director::status), played.director.as_ref().map(Director::status), "{what} saved at {at}: objectives after tick {tick}");
        }
    }
}

#[test]
fn a_skirmish_goes_on_as_it_would_have() {
    check("skirmish", || ai_match(&MapRef::Skirmish, 1, 3, Difficulty::Hard), &[1, 1_503, 7_777], 1_200);
}

/// Saved with a scout on its round, and with raiders out.
#[test]
fn an_expert_ais_match_goes_on_as_it_would_have() {
    check("saddleback, Expert", || ai_match(&MapRef::Bundled { name: "saddleback".into() }, 1, 2, Difficulty::Expert), &[4_003, 9_001], 1_200);
}

#[test]
fn a_team_match_with_fleets_goes_on_as_it_would_have() {
    check("stillwater 2v2", || ai_match(&MapRef::Bundled { name: "stillwater".into() }, 2, 5, Difficulty::Normal), &[4_001, 12_000], 1_500);
}

#[test]
fn every_campaign_level_goes_on_as_it_would_have() {
    std::thread::scope(|scope| {
        for each in sim_core::sim::campaign::all() {
            scope.spawn(|| check(&each.id, || level(&each.id), &[1_234, 5_000], 1_500));
        }
    });
}

/// Orders given while paused are not lost.
#[test]
fn orders_waiting_for_the_next_tick_are_kept() {
    let start = || ai_match(&MapRef::Skirmish, 1, 1, Difficulty::Easy);
    let mut moment = start();
    step(&mut moment);
    moment.pending = vec![SimCommand::Stop { units: vec![moment.world.units[0].0] }];
    let opened = Moment::from_bytes(&moment.to_bytes().unwrap(), &start()).unwrap();
    assert_eq!(opened.pending, moment.pending);
}

fn why(bytes: &[u8], start: &Moment) -> SaveError {
    Moment::from_bytes(bytes, start).err().expect("does not open")
}

#[test]
fn damaged_saves_and_other_matches_are_refused() {
    let mut moment = ai_match(&MapRef::Skirmish, 1, 1, Difficulty::Easy);
    for _ in 0..50 {
        step(&mut moment);
    }
    let bytes = moment.to_bytes().unwrap();
    let start = ai_match(&MapRef::Skirmish, 1, 1, Difficulty::Easy);
    assert!(matches!(why(b"not a saved match", &start), SaveError::Damaged(_)));
    assert!(matches!(why(&bytes[..bytes.len() / 2], &start), SaveError::Damaged(_)));
    // A few of the packed bytes can change and unpack to the very same match, which may open.
    const PLACES: usize = 100;
    let mut refused = 0;
    for place in 0..PLACES {
        let at = bytes.len() / 10 + bytes.len() * 8 / 10 * place / PLACES;
        let mut changed = bytes.clone();
        changed[at] ^= 0x55;
        match Moment::from_bytes(&changed, &start) {
            Err(SaveError::Damaged(_)) => refused += 1,
            Err(other) => panic!("byte {at} changed: {other}"),
            Ok(opened) => assert!(opened.to_bytes().unwrap() == bytes, "byte {at} changed: opens as another match"),
        }
    }
    assert!(refused > PLACES * 9 / 10, "only {refused} of {PLACES} damaged saves are refused");
    let elsewhere = ai_match(&MapRef::Bundled { name: "highland".into() }, 1, 1, Difficulty::Easy);
    assert!(matches!(why(&bytes, &elsewhere), SaveError::Damaged(_)));
}
