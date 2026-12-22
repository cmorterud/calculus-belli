//! Runs with no window: a match for its checksum, a replay checked, and every sound in turn.

use sim_engine::ai::{AiBrain, Difficulty, advance_ai_vs_ai};
use sim_engine::ai_strategy::Strategy;
use sim_engine::audio::{self, SoundEngine};
use sim_engine::replay::{MapRef, Replay};
use sim_engine::settings::Settings;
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

/// Plays each sound in turn, to hear them without playing a match.
pub fn sound_check() {
    let engine = match SoundEngine::start() {
        Ok(engine) => engine,
        Err(error) => {
            eprintln!("sound could not start: {error}");
            std::process::exit(1);
        }
    };
    engine.set_volume(Settings::default().master_gain());
    let wait = |seconds: u64| std::thread::sleep(std::time::Duration::from_secs(seconds));
    let quiet = [audio::BedLevel::default(); audio::BEDS];
    // Each continuous sound in turn, zoomed all the way in: a few, then a crowd, and the sea
    // from the left, then the right.
    let sounds = [
        ("one builder", audio::Bed::Build, audio::BedLevel::new(1.0, 0.0, 0.33)),
        ("ten builders", audio::Bed::Build, audio::BedLevel::new(1.0, 0.0, 0.83)),
        ("one factory", audio::Bed::Factory, audio::BedLevel::new(1.0, 0.0, 0.33)),
        ("ten factories", audio::Bed::Factory, audio::BedLevel::new(1.0, 0.0, 0.83)),
        ("the sea, from the left", audio::Bed::Ocean, audio::BedLevel::new(1.0, -1.0, 0.0)),
        ("the sea, from the right", audio::Bed::Ocean, audio::BedLevel::new(1.0, 1.0, 0.0)),
        ("one ship under way", audio::Bed::Sailing, audio::BedLevel::new(0.5, 0.0, 0.0)),
        ("a fleet under way", audio::Bed::Sailing, audio::BedLevel::new(0.85, 0.0, 0.0)),
        ("tanks moving", audio::Bed::Engines, audio::BedLevel::new(0.75, 0.0, 0.0)),
        ("aircraft passing", audio::Bed::Aircraft, audio::BedLevel::new(0.75, 0.0, 0.0)),
        ("Directorate vehicles gliding", audio::Bed::Glide, audio::BedLevel::new(0.75, 0.0, 0.0)),
        ("Breakers' vehicles driving", audio::Bed::Drive, audio::BedLevel::new(0.75, 0.0, 0.0)),
    ];
    for (name, bed, level) in sounds {
        println!("{name}");
        let mut beds = quiet;
        beds[bed as usize] = level;
        engine.set_beds(&beds);
        wait(4);
    }
    engine.set_beds(&quiet);
    wait(1);
    // Then each sound that plays once, the fighting first and the great explosions last.
    let once = |sound: audio::OneShot| audio::SoundEvent { sound, gain: 1.0, pan: 0.0 };
    let shots = [
        ("a light gun", audio::OneShot::Gun(0.1)),
        ("a heavy gun", audio::OneShot::Gun(0.9)),
        ("a laser", audio::OneShot::Laser),
        ("a cruise missile launched", audio::OneShot::Missile),
        ("a T2 artillery installation firing", audio::OneShot::Artillery { size: 0.55, far: 0.0 }),
        ("a T3 artillery installation firing", audio::OneShot::Artillery { size: 1.0, far: 0.0 }),
        ("a T3 artillery installation firing, far off", audio::OneShot::Artillery { size: 1.0, far: 0.6 }),
        ("a Directorate light gun", audio::OneShot::SurveyGun(0.1)),
        ("a Directorate heavy gun", audio::OneShot::SurveyGun(0.9)),
        ("a Breakers' light rail gun", audio::OneShot::RailGun(0.1)),
        ("a Breakers' heavy rail gun", audio::OneShot::RailGun(0.9)),
        ("a shell striking", audio::OneShot::Impact(0.2)),
        ("a heavy blast", audio::OneShot::Impact(0.9)),
        ("a shell striking a shield", audio::OneShot::ShieldStrike(0.2)),
        ("a missile striking a shield", audio::OneShot::ShieldStrike(0.9)),
        ("a shield breaking", audio::OneShot::ShieldDown(0.6)),
        ("a shield coming up", audio::OneShot::ShieldUp(0.6)),
        ("a tank destroyed", audio::OneShot::Destroyed(0.3)),
        ("a large unit destroyed", audio::OneShot::Destroyed(0.9)),
        ("a strategic missile launched", audio::OneShot::LaunchWarning),
        ("ordered to move", audio::OneShot::Order(audio::Cue::Move)),
        ("ordered to attack", audio::OneShot::Order(audio::Cue::Attack)),
        ("ordered to assist", audio::OneShot::Order(audio::Cue::Support)),
        ("ordered to build", audio::OneShot::Order(audio::Cue::Build)),
        ("an order refused", audio::OneShot::Order(audio::Cue::Refused)),
        ("a button pressed", audio::OneShot::Click),
    ];
    for (name, sound) in shots {
        println!("{name}");
        engine.play(once(sound));
        wait(2);
    }
    println!("a commander blowing up");
    engine.play(once(audio::OneShot::CommanderExplosion));
    wait(5);
    println!("a strategic missile striking");
    engine.play(once(audio::OneShot::Nuke));
    wait(11);
    println!("selecting a unit");
    engine.play_select();
    wait(1);
    println!("Commander under attack");
    engine.play_alarm();
    wait(2);
    // The score, calm, then building as a fight would, then settling.
    let music = Settings::default().music_gain();
    for (name, intensity, seconds) in [("the score, calm", 0.0, 15), ("the score in a skirmish", 0.35, 10), ("the score in a battle", 1.0, 15), ("the score settling", 0.0, 10)] {
        println!("{name}");
        engine.set_music(music, intensity);
        wait(seconds);
    }
    engine.set_music(0.0, 0.0);
    wait(4);
    println!("{} frames played", engine.frames_played());
}
