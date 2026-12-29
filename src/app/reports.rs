//! Runs that report on the game's numbers and end: how the balance was derived, the soak, the
//! fuzzer, and every sound in turn.

use std::path::PathBuf;
use std::sync::Arc;

use sim_engine::ai::Difficulty;
use sim_engine::ai_strategy::Strategy;
use sim_engine::audio::{self, SoundEngine};
use sim_engine::render::instances::Gunnery;
use sim_engine::replay::MapRef;
use sim_engine::settings::Settings;
use sim_engine::sim::blueprints::BlueprintDb;
use sim_engine::sim::scenario::MapSource;
use sim_engine::soak::run_soak_as;
use sim_engine::{balance, experimentals, factions, own_weapons, price_list, stat_sources};

use super::options::{Options, resolve_factions};

/// Runs the report the options ask for, if they ask for one, and says whether they did. The
/// soak and the fuzzer end the program themselves when they find something wrong.
pub fn run_report(options: &Options, map_source: &MapSource, map_ref: &MapRef) -> bool {
    if options.sound_check {
        sound_check();
        return true;
    }
    if let Some(which) = options.balance_derive.as_deref() {
        derive_report(which);
        return true;
    }
    if options.balance {
        balance::report(&Arc::new(BlueprintDb::standard()));
        return true;
    }
    if let Some(matches) = options.fuzz {
        let defaults = sim_engine::fuzz::FuzzSettings::default();
        let settings = sim_engine::fuzz::FuzzSettings { map: map_ref.clone(), per_team: options.per_team.max(1), max_ticks: options.fuzz_ticks.unwrap_or(defaults.max_ticks), ..defaults };
        let out = options.fuzz_out.clone().unwrap_or_else(|| PathBuf::from("fuzz-failures"));
        if !sim_engine::fuzz_runs::run_fuzz(options.seed.unwrap_or(1), matches, options.threads.unwrap_or(6), &settings, &out) {
            std::process::exit(1);
        }
        return true;
    }
    if let Some(matches) = options.soak {
        let strategies = options.soak_strategies.unwrap_or([Strategy::balanced(); 2]);
        let difficulties = options.soak_difficulties.unwrap_or([Difficulty::Normal; 2]);
        if options.soak_difficulties.is_some() {
            println!("difficulties: blue {:?}, red {:?}", difficulties[0], difficulties[1]);
        }
        println!("strategies: blue {}, red {}", strategies[0].id, strategies[1].id);
        if map_source.per_team() > 1 {
            println!("teams: {0}v{0}", map_source.per_team());
        }
        let factions = match resolve_factions(options.factions.as_ref()) {
            Ok(factions) => factions,
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(2);
            }
        };
        if options.factions.is_some() {
            let db = BlueprintDb::standard();
            println!("factions: blue {}, red {}", db.faction(factions[0]).key, db.faction(factions[1]).key);
        }
        let mut report = run_soak_as(options.seed.unwrap_or(1), matches, options.threads.unwrap_or(6), map_source, difficulties, strategies, factions);
        if !report.print(!options.no_tick_gate) {
            std::process::exit(1);
        }
        return true;
    }
    false
}

/// `--balance-derive`: how one set of the numbers in data/units.toml came about.
fn derive_report(which: &str) {
    match which {
        "t1" => balance::derive_t1_report(),
        "t2" => balance::derive_t2_report(),
        "t3" => balance::derive_t3_report(),
        "t1-air" => balance::derive_t1_air_report(),
        "air-bases" => balance::derive_air_bases_report(),
        "counters" => balance::derive_counters_report(),
        "missile-cruiser" => balance::derive_missile_cruiser_report(),
        "swaps" => balance::derive_swaps_report(),
        "factions" => factions::derive_factions_report(),
        "own-weapons" => own_weapons::derive_own_weapons_report(),
        "quality" => factions::derive_quality_report(),
        "structures" => balance::derive_structures_report(),
        "battle-line" => balance::derive_battle_line_report(),
        "domains" => balance::derive_domains_report(),
        "list" => price_list::list_report(&BlueprintDb::standard()),
        "enhancements" => price_list::enhancement_report(&BlueprintDb::standard()),
        "factories" => price_list::factory_report(&BlueprintDb::standard()),
        "sources" => price_list::sources_report(&BlueprintDb::standard()),
        "stat-sources" => stat_sources::sources_report(&BlueprintDb::standard(), None),
        other if other.starts_with("family ") => stat_sources::sources_report(&BlueprintDb::standard(), Some(&other["family ".len()..])),
        other if other.starts_with("experimental ") => experimentals::report(&other["experimental ".len()..]),
        other if other.starts_with("unit ") => price_list::unit_report(&BlueprintDb::standard(), &other["unit ".len()..]),
        other => println!("--balance-derive takes t1, t2, t3, t1-air, air-bases, counters, missile-cruiser, swaps, factions, own-weapons, quality, structures, battle-line, domains, list, enhancements, factories, sources, stat-sources, family <name>, unit <key>, or experimental <key>, not {other}"),
    }
}

/// Plays each sound in turn, to hear them without playing a match.
fn sound_check() {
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
        ("a laser", audio::OneShot::Laser(Gunnery::Powder)),
        ("a cruise missile launched", audio::OneShot::Missile(Gunnery::Powder)),
        ("a torpedo launched", audio::OneShot::Torpedo),
        ("a T2 artillery installation firing", audio::OneShot::Artillery { size: 0.55, far: 0.0, gunnery: Gunnery::Powder }),
        ("a T3 artillery installation firing", audio::OneShot::Artillery { size: 1.0, far: 0.0, gunnery: Gunnery::Powder }),
        ("a T3 artillery installation firing, far off", audio::OneShot::Artillery { size: 1.0, far: 0.6, gunnery: Gunnery::Powder }),
        ("a Directorate light gun", audio::OneShot::SurveyGun(0.1)),
        ("a Directorate heavy gun", audio::OneShot::SurveyGun(0.9)),
        ("a Breakers' light rail gun", audio::OneShot::RailGun(0.1)),
        ("a Breakers' heavy rail gun", audio::OneShot::RailGun(0.9)),
        ("a shell striking", audio::OneShot::Impact(0.2, Gunnery::Powder)),
        ("a heavy blast", audio::OneShot::Impact(0.9, Gunnery::Powder)),
        ("a shell striking a shield", audio::OneShot::ShieldStrike(0.2)),
        ("a missile striking a shield", audio::OneShot::ShieldStrike(0.9)),
        ("a shield breaking", audio::OneShot::ShieldDown(0.6)),
        ("a shield coming up", audio::OneShot::ShieldUp(0.6)),
        ("a tank destroyed", audio::OneShot::Destroyed(0.3, Gunnery::Powder)),
        ("a large unit destroyed", audio::OneShot::Destroyed(0.9, Gunnery::Powder)),
        ("a Directorate laser", audio::OneShot::Laser(Gunnery::Field)),
        ("a Directorate missile launched", audio::OneShot::Missile(Gunnery::Field)),
        ("a Directorate T3 artillery installation firing", audio::OneShot::Artillery { size: 1.0, far: 0.0, gunnery: Gunnery::Field }),
        ("a Directorate heavy blast", audio::OneShot::Impact(0.9, Gunnery::Field)),
        ("a large Directorate unit destroyed", audio::OneShot::Destroyed(0.9, Gunnery::Field)),
        ("a Breakers' laser", audio::OneShot::Laser(Gunnery::Rail)),
        ("a Breakers' missile launched", audio::OneShot::Missile(Gunnery::Rail)),
        ("a Breakers' T3 artillery installation firing", audio::OneShot::Artillery { size: 1.0, far: 0.0, gunnery: Gunnery::Rail }),
        ("a Breakers' heavy blast", audio::OneShot::Impact(0.9, Gunnery::Rail)),
        ("a large Breakers' unit destroyed", audio::OneShot::Destroyed(0.9, Gunnery::Rail)),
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
    engine.play(once(audio::OneShot::CommanderExplosion(Gunnery::Powder)));
    wait(5);
    println!("a strategic missile striking");
    engine.play(once(audio::OneShot::Nuke(Gunnery::Powder)));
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
