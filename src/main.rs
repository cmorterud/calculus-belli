//! The program: reads what it was asked to do, and does it (`app`).
#![allow(clippy::disallowed_types)]

mod app;

use std::path::PathBuf;
use std::sync::Arc;

use sim_engine::ai_strategy::Strategy;
use sim_engine::sim::blueprints::BlueprintDb;
use sim_engine::sim::scenario::MapSource;
use sim_engine::soak::run_soak_as;

use app::game::run_windowed;
use app::headless::{run_headless, sound_check};
use app::online::{online_join, play_online};
use app::options::{DEFAULT_SEED, map_file_text, map_ref_of, parse_options, resolve_factions};
use app::page::cannot_start;
use app::replays::open_replay;
#[cfg(target_arch = "wasm32")]
use app::page::{show_scenario_page, show_unit_database, show_why_it_cannot_start};
#[cfg(target_arch = "wasm32")]
use app::replays::web_replay;
#[cfg(not(target_arch = "wasm32"))]
use app::headless::check_replay;
#[cfg(not(target_arch = "wasm32"))]
use app::pictures::{run_landscape, run_polish};
#[cfg(not(target_arch = "wasm32"))]
use app::set_pieces::run_set_pieces;

/// The browser's simulation worker starts here (`sim_worker`), with the messages that came
/// while the game was loading.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn sim_worker_main(queued: js_sys::Array) {
    sim_engine::sim_worker::worker_main(queued);
}

fn main() {
    #[cfg(target_arch = "wasm32")]
    {
        sim_engine::crash::install();
        let _ = console_log::init_with_level(log::Level::Warn);
        if show_unit_database() || show_scenario_page() {
            return;
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    env_logger::init();
    let options = match parse_options() {
        Ok(Some(options)) => options,
        // The page is asking which map to play.
        Ok(None) => return,
        Err(message) => {
            println!("{message}");
            #[cfg(target_arch = "wasm32")]
            show_why_it_cannot_start(&message);
            return;
        }
    };
    let seed = options.seed.unwrap_or(DEFAULT_SEED);
    let bundled = options.map.as_ref().and_then(|name| name.to_str()).and_then(sim_engine::sim::maps::bundled);
    let scenario = match options.scenario.as_deref() {
        None => None,
        Some(id) => match sim_engine::sim::playtest_scenarios::find(id) {
            Some(scenario) => Some(scenario),
            None => {
                let ids: Vec<String> = sim_engine::sim::playtest_scenarios::all().into_iter().map(|scenario| scenario.id).collect();
                return cannot_start(&format!("unknown scenario {id}: the scenarios are {}", ids.join(", ")));
            }
        },
    };
    // The tutorial's first lesson, or the one asked for.
    let tutorial_start = match &options.tutorial {
        None => None,
        Some(None) => Some(0),
        Some(Some(id)) => match sim_engine::sim::lessons::find(id) {
            Some(index) => Some(index),
            None => {
                let ids: Vec<String> = sim_engine::sim::lessons::all().into_iter().map(|lesson| lesson.id).collect();
                return cannot_start(&format!("unknown lesson {id}: the lessons are {}", ids.join(", ")));
            }
        },
    };
    // The campaign's first level, or the one asked for.
    let campaign_start = match &options.campaign {
        None => None,
        Some(None) => Some(0),
        Some(Some(id)) => match sim_engine::sim::campaign::position(id) {
            Some(index) => Some(index),
            None => {
                let ids: Vec<&str> = sim_engine::sim::campaign::all().iter().map(|level| level.id.as_str()).collect();
                return cannot_start(&format!("unknown campaign level {id}: the levels are {}", ids.join(", ")));
            }
        },
    };
    let generated = match options.generate.as_ref().map(sim_engine::sim::maps::MapSettings::chosen) {
        None => None,
        Some(Ok(settings)) => Some(settings),
        Some(Err(problem)) => return cannot_start(&format!("cannot generate that map: {problem}")),
    };
    let describe = |map: &sim_engine::sim::scenario::MapData| {
        let trees = map.scenery.iter().filter(|(kind, _)| *kind == sim_engine::sim::components::WreckKind::Tree).count();
        println!("map {}: {} km, {} materiel deposits, {} trees and {} rocks", map.name, map.map_units / 1024, map.deposits.len(), trees, map.scenery.len() - trees);
    };
    let map_source = match &options.map {
        _ if campaign_start.is_some() => MapSource::campaign(campaign_start.expect("just checked")),
        _ if tutorial_start.is_some() => MapSource::Lesson(Arc::new(sim_engine::sim::lessons::all().swap_remove(tutorial_start.expect("just checked")))),
        _ if scenario.is_some() => MapSource::Scenario(Arc::new(scenario.expect("just checked"))),
        _ if generated.is_some() => {
            let settings = generated.expect("just checked");
            let map = sim_engine::sim::maps::generate(&settings);
            println!(
                "generated: {} of {} km for {} players, {} resources, {} reclaim, {} terrain{}, map seed {}",
                settings.kind,
                settings.size_km,
                settings.players,
                settings.resources,
                settings.reclaim,
                settings.terrain,
                if settings.water.is_empty() { String::new() } else { format!(", {} water", settings.water) },
                settings.seed
            );
            describe(&map);
            MapSource::Map(Arc::new(map))
        }
        None => MapSource::Skirmish,
        Some(name) if name.to_str() == Some("playtest") => MapSource::Playtest,
        Some(name) if map_file_text(name).is_some() => {
            let settings = match map_file_text(name).expect("just checked").and_then(|text| sim_engine::sim::maps::MapSettings::from_file(&text)) {
                Ok(settings) => settings,
                Err(problem) => return cannot_start(&problem),
            };
            println!("map file: {} ({}), a {} map of {} km for {} players, map seed {}", settings.name, settings.id, settings.kind, settings.size_km, settings.players, settings.seed);
            let map = sim_engine::sim::maps::generate(&settings);
            describe(&map);
            MapSource::Map(Arc::new(map))
        }
        Some(_) if bundled.is_some() => {
            let map = bundled.expect("just checked");
            describe(&map);
            MapSource::Map(Arc::new(map))
        }
        Some(name) => {
            return cannot_start(&format!("unknown map {}: the maps are {}, and the playtest sandbox", name.display(), sim_engine::sim::maps::BUNDLED.join(", ")));
        }
    };
    // A team match, on a map with starts for that many a side (GAME_SPECIFICATION.md §17.2).
    let per_team = options.per_team.max(1);
    let map_source = match map_source.clone().teams(per_team) {
        Some(source) => source,
        None => {
            return cannot_start(&format!(
                "this map has no starts for {per_team}v{per_team}: Saddleback holds 2v2 and 3v3, Stillwater 2v2, Scattered Isles 2v2 and 4v4, and a generated map 2v2 with 4 starts and 4v4 with 8"
            ));
        }
    };
    let map_ref = map_ref_of(&options);
    if options.sound_check {
        sound_check();
        return;
    }
    if let Some(tier) = options.balance_derive.as_deref() {
        match tier {
            "t1" => sim_engine::balance::derive_t1_report(),
            "t2" => sim_engine::balance::derive_t2_report(),
            "t3" => sim_engine::balance::derive_t3_report(),
            "t1-air" => sim_engine::balance::derive_t1_air_report(),
            "air-bases" => sim_engine::balance::derive_air_bases_report(),
            "counters" => sim_engine::balance::derive_counters_report(),
            "factions" => sim_engine::factions::derive_factions_report(),
            "quality" => sim_engine::factions::derive_quality_report(),
            "structures" => sim_engine::balance::derive_structures_report(),
            "battle-line" => sim_engine::balance::derive_battle_line_report(),
            "domains" => sim_engine::balance::derive_domains_report(),
            "list" => sim_engine::price_list::list_report(&sim_engine::sim::blueprints::BlueprintDb::standard()),
            "enhancements" => sim_engine::price_list::enhancement_report(&sim_engine::sim::blueprints::BlueprintDb::standard()),
            "factories" => sim_engine::price_list::factory_report(&sim_engine::sim::blueprints::BlueprintDb::standard()),
            "sources" => sim_engine::price_list::sources_report(&sim_engine::sim::blueprints::BlueprintDb::standard()),
            "stat-sources" => sim_engine::stat_sources::sources_report(&sim_engine::sim::blueprints::BlueprintDb::standard(), None),
            other if other.starts_with("family ") => sim_engine::stat_sources::sources_report(&sim_engine::sim::blueprints::BlueprintDb::standard(), Some(&other["family ".len()..])),
            other if other.starts_with("experimental ") => sim_engine::experimentals::report(&other["experimental ".len()..]),
            other if other.starts_with("unit ") => sim_engine::price_list::unit_report(&sim_engine::sim::blueprints::BlueprintDb::standard(), &other["unit ".len()..]),
            other => println!("--balance-derive takes t1, t2, t3, t1-air, air-bases, counters, factions, quality, structures, battle-line, domains, list, enhancements, factories, sources, stat-sources, family <name>, unit <key>, or experimental <key>, not {other}"),
        }
        return;
    }
    if options.balance {
        sim_engine::balance::report(&std::sync::Arc::new(sim_engine::sim::blueprints::BlueprintDb::standard()));
        return;
    }
    if let Some(matches) = options.fuzz {
        let defaults = sim_engine::fuzz::FuzzSettings::default();
        let settings = sim_engine::fuzz::FuzzSettings { map: map_ref.clone(), per_team, max_ticks: options.fuzz_ticks.unwrap_or(defaults.max_ticks), ..defaults };
        let out = options.fuzz_out.clone().unwrap_or_else(|| PathBuf::from("fuzz-failures"));
        if !sim_engine::fuzz_runs::run_fuzz(options.seed.unwrap_or(1), matches, options.threads.unwrap_or(6), &settings, &out) {
            std::process::exit(1);
        }
        return;
    }
    if let Some(matches) = options.soak {
        let strategies = options.soak_strategies.unwrap_or([Strategy::balanced(); 2]);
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
        let mut report = run_soak_as(options.seed.unwrap_or(1), matches, options.threads.unwrap_or(6), &map_source, strategies, factions);
        if !report.print(!options.no_tick_gate) {
            std::process::exit(1);
        }
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let (Some(_), Some(path)) = (options.headless_ticks, &options.replay) {
        check_replay(path);
        return;
    }
    if let Some(ticks) = options.headless_ticks {
        let record = options.record.as_ref().map(|path| (path.as_path(), map_ref.clone()));
        run_headless(seed, ticks, options.battle, &map_source, !options.no_fog, record);
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(directory) = &options.polish_dir {
        run_polish(&options, directory);
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(directory) = &options.set_pieces_dir {
        run_set_pieces(&options, directory);
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(directory) = &options.landscape_dir {
        run_landscape(seed, &options, &map_source, directory);
        return;
    }
    if options.online.is_some() {
        let join = match online_join(seed, &options, per_team) {
            Ok(join) => join,
            Err(message) => return cannot_start(&message),
        };
        #[cfg(not(target_arch = "wasm32"))]
        play_online(options, &join);
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(play_online(options, join));
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(path) = &options.replay {
        let opened = std::fs::read(path).map_err(|error| format!("cannot read {path}: {error}")).and_then(|bytes| open_replay(&bytes));
        match opened {
            Ok((replay, source)) => pollster::block_on(run_windowed(replay.header.seed, options, source, replay.header.map.clone(), Some(replay), None)),
            Err(message) => cannot_start(&message),
        }
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    pollster::block_on(run_windowed(seed, options, map_source, map_ref, None, None));
    // The browser cannot block while the graphics device starts, so the game starts once it has.
    // A replay is fetched first, from the page (index.html, `simLoadReplay`).
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(async move {
        if let Some(which) = options.replay.clone() {
            match web_replay::load(&which).await.and_then(|bytes| open_replay(&bytes)) {
                Ok((replay, source)) => run_windowed(replay.header.seed, options, source, replay.header.map.clone(), Some(replay), None).await,
                Err(message) => cannot_start(&message),
            }
        } else {
            run_windowed(seed, options, map_source, map_ref, None, None).await;
        }
    });
}
