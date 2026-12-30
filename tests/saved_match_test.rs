//! Saving a match through its driver and going on with it, as the window does (src/driver.rs,
//! src/saves.rs). What the simulation itself saves is in crates/sim-core/tests/save_test.rs.
#![allow(clippy::disallowed_types)]

use std::time::{Duration, Instant};

use sim_engine::ai::Difficulty;
use sim_engine::ai_strategy::Strategy;
use sim_engine::driver::{check_saved, CommandSource, DriverOptions, Saved, SimDriver, Start};
use sim_engine::math::fp::{fp_int, Vec2Fp};
use sim_engine::replay::{MapRef, Replay};
use sim_engine::save::SaveError;
use sim_engine::seats::{AiSeat, Seats};
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::{PlayerId, Team};
use sim_engine::sim::scenario::Scenario;

const SEED: u64 = 5;

fn scenario(map: &MapRef) -> Scenario {
    map.resolve(1).unwrap().scenario(SEED)
}

fn recording(map: &MapRef) -> Replay {
    Replay::new(Replay::header_for(&scenario(map).world, SEED, map.clone(), 1, |slot| format!("player {slot}")))
}

/// Waits until `ready` gives something.
fn wait<T>(what: &str, mut ready: impl FnMut() -> Option<T>) -> T {
    let started = Instant::now();
    loop {
        if let Some(found) = ready() {
            return found;
        }
        assert!(started.elapsed() < Duration::from_secs(60), "{what} never came");
        std::thread::yield_now();
    }
}

fn play_to(driver: &SimDriver, tick: u32) -> Replay {
    driver.set_paused(false);
    wait("the tick", || driver.try_snapshot().filter(|snapshot| snapshot.tick >= tick));
    driver.replay().expect("the match is recorded")
}

/// Plays `map` to tick 900, gives an order while paused, saves, and plays on both the match and the
/// saved one: the same orders and checksums, and one replay of the whole match from each.
fn saved_and_gone_on_with(map: &MapRef, source: CommandSource) -> Saved {
    let paused = DriverOptions { start_paused: true, ..DriverOptions::default() };
    let match_scenario = scenario(map);
    let seat = if let CommandSource::PlayerVsAi { seats, .. } = source { seats.human() } else { PlayerId(0) };
    let commander = match_scenario.world.commanders[seat.index()].expect("a commander");
    let driver = SimDriver::start_recorded(match_scenario, source, false, DriverOptions { fast_forward_ticks: 900, ..paused }, Some(recording(map)));
    // Paused at 900 by then, so the order waits.
    wait("the first snapshot", || driver.try_snapshot());
    driver.send(SimCommand::Move { units: vec![commander], goal: Vec2Fp::new(fp_int(900), fp_int(900)) });
    driver.request_save();
    let saved = wait("the save", || driver.take_saved());
    assert_eq!(saved.tick, 900);
    let through = play_to(&driver, 1_500).up_to(1_500);
    drop(driver);
    assert!(through.commands_at(900).iter().any(|given| given.player == seat), "the order given while paused came first after it");

    let bytes = saved.bytes.clone().expect("it saves");
    assert_eq!(check_saved(scenario(map), source, &bytes), Ok(()));
    let start = Start { recording: saved.recording.clone(), saved: Some(bytes.into()) };
    let resumed = SimDriver::start_recorded(scenario(map), source, false, paused, start);
    let first = wait("the first snapshot", || resumed.try_snapshot());
    assert_eq!(first.tick, 900, "it opens where it was saved");
    let whole = play_to(&resumed, 1_500);
    assert_eq!(whole.up_to(1_500), through, "the same match, order for order and checksum for checksum");
    assert_eq!(whole.verify(), Ok(None), "its replay plays from the very start");
    saved
}

#[test]
fn a_match_against_the_ai_goes_on_as_if_never_left() {
    let map = MapRef::Skirmish;
    let source = CommandSource::PlayerVsAi { seed: SEED, seats: Seats::against(AiSeat { difficulty: Difficulty::Normal, strategy: Strategy::balanced() }) };
    let bytes = saved_and_gone_on_with(&map, source).bytes.unwrap();
    let cut = &bytes[..bytes.len() / 2];
    assert!(matches!(check_saved(scenario(&map), source, cut), Err(SaveError::Damaged(_))), "half a file is refused");
    let elsewhere = MapRef::Bundled { name: "highland".into() };
    assert!(check_saved(scenario(&elsewhere), source, &bytes).is_err(), "and so is one of another map");
}

/// From Red's seat, against an AI with a level and a strategy of its own.
#[test]
fn a_match_played_from_another_seat_goes_on_too() {
    let ai = |level, strategy| AiSeat::named(level, strategy, SEED, 0).unwrap();
    let source = CommandSource::PlayerVsAi { seed: SEED, seats: Seats::new(PlayerId(1), &[ai("hard", "rush"), ai("easy", "turtle")]).unwrap() };
    let driver = SimDriver::start_with(scenario(&MapRef::Skirmish), source, false, DriverOptions { viewer: Some(Team::Red), fast_forward_ticks: 600, start_paused: true, ..DriverOptions::default() });
    let seen = wait("the first snapshot", || driver.try_snapshot());
    assert!(seen.units.iter().any(|unit| unit.team == Team::Red && !unit.ally) && seen.units.iter().filter(|unit| unit.team == Team::Red).count() == 1, "nothing but the person's commander, whom no AI moves");
    saved_and_gone_on_with(&MapRef::Skirmish, source);
}

#[test]
fn a_campaign_level_goes_on_with_its_script() {
    saved_and_gone_on_with(&MapRef::Campaign { id: "the_narrows".into() }, CommandSource::Campaign(0));
}

#[test]
fn a_replay_is_not_saved() {
    let source = CommandSource::AiVsAi { seed: SEED, ticks: 40 };
    let driver = SimDriver::start_recorded(scenario(&MapRef::Skirmish), source, false, DriverOptions::default(), Some(recording(&MapRef::Skirmish)));
    while !driver.is_finished() {
        std::thread::yield_now();
    }
    let replay: &'static Replay = Box::leak(Box::new(driver.replay().unwrap()));
    let playing = SimDriver::start_with(replay.scenario().unwrap(), CommandSource::Replay(replay), false, DriverOptions { start_paused: true, ..DriverOptions::default() });
    playing.request_save();
    playing.set_paused(false);
    while !playing.is_finished() {
        std::thread::yield_now();
    }
    assert!(playing.take_saved().is_none());
}
