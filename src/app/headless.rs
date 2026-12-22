//! Runs with no window: a match for its checksum, and a replay checked.

use sim_engine::ai::{AiBrain, Difficulty, advance_ai_vs_ai};
use sim_engine::ai_strategy::Strategy;
use sim_engine::replay::{MapRef, Replay};
use sim_engine::sim::scenario::{self, MapSource, Scenario, advance_scripted};

use web_time::Instant;

/// The match for the seed, or the scripted battle, with fog of war on or off. The battle shows
/// everything either way.
pub fn make_scenario(seed: u64, battle: bool, map: &MapSource, fog: bool) -> Scenario {
    if battle {
        scenario::default_battle(seed)
    } else {
        map.scenario(seed).with_fog_of_war(fog)
    }
}

pub fn run_headless(seed: u64, ticks: u32, battle: bool, map: &MapSource, fog: bool, record: Option<(&std::path::Path, MapRef)>) {
    let scenario = make_scenario(seed, battle, map, fog);
    let opening = scenario.opening_commands;
    let mut world = scenario.world;
    let mut brains: Vec<AiBrain> = (0..world.players.len()).map(|player| AiBrain::for_player(&world, sim_engine::sim::components::PlayerId(player as u8), seed, Difficulty::Normal, Strategy::balanced())).collect();
    let mut replay = record.as_ref().filter(|_| !battle).map(|(_, map_ref)| Replay::new(Replay::header_for(&world, seed, map_ref.clone(), map.per_team(), |slot| sim_engine::observer::default_name(&world.players, slot, false))));
    let started = Instant::now();
    while world.current_tick < ticks && world.match_result.is_none() {
        if battle {
            advance_scripted(&mut world, &opening, seed);
        } else if let Some(replay) = &mut replay {
            let commands = sim_engine::ai::ai_commands(&world, &mut brains);
            replay.record(world.current_tick, &commands);
            world.advance_tick(&commands.into_iter().map(|given| given.command).collect::<Vec<_>>());
            replay.after_tick(&world);
        } else {
            advance_ai_vs_ai(&mut world, &mut brains);
        }
    }
    if let (Some(mut replay), Some((path, _))) = (replay, record) {
        replay.finish(&world);
        let bytes = replay.to_bytes();
        match std::fs::write(path, &bytes) {
            Ok(()) => println!("replay saved: {} ({} KB, {} ticks with orders)", path.display(), bytes.len() / 1024, replay.ticks.len()),
            Err(error) => println!("cannot write {}: {error}", path.display()),
        }
    }
    println!(
        "headless: tick {} checksum {:016x} ({} units, {} projectiles, {:.2} ms per tick)",
        world.current_tick,
        world.compute_checksum(),
        world.units.len(),
        world.projectiles.len(),
        started.elapsed().as_secs_f64() * 1000.0 / f64::from(world.current_tick.max(1)),
    );
}

/// Plays a replay file without a window, checks every checksum, and exits with failure if it
/// cannot be read or plays out differently.
#[cfg(not(target_arch = "wasm32"))]
pub fn check_replay(path: &str) {
    let started = Instant::now();
    let checked = std::fs::read(path).map_err(|error| format!("cannot read {path}: {error}")).and_then(|bytes| Replay::from_bytes(&bytes).map_err(|error| error.to_string())).and_then(|replay| {
        let verdict = replay.verify().map_err(|error| error.to_string())?;
        Ok((replay, verdict))
    });
    match checked {
        Ok((replay, None)) => println!("replay: {} ticks, every checksum matches ({:.1} s)", replay.end.tick, started.elapsed().as_secs_f64()),
        Ok((_, Some(tick))) => {
            println!("replay: parts ways with the recording by tick {tick}");
            std::process::exit(1);
        }
        Err(why) => {
            println!("replay: {why}");
            std::process::exit(1);
        }
    }
}
