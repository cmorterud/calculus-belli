//! The program: reads what it was asked to do, and does it (`app`).
#![allow(clippy::disallowed_types)]

mod app;

use app::game::run_windowed;
use app::headless::run_headless;
use app::map_choice::map_choice;
use app::online::{online_join, play_online};
use app::options::{DEFAULT_SEED, map_ref_of, parse_options};
use app::page::cannot_start;
use app::replays::open_replay;
use app::saves::{Resume, load};
use app::reports::run_report;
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

/// The map editor's worker (assets/web/map-editor.js) asks these three.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn map_editor_open(file: &str) -> Result<String, String> {
    sim_engine::map_editor::open(file)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn map_editor_file(map: &str) -> Result<String, String> {
    sim_engine::map_editor::file(map)
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn map_editor_sketch(map: &str, side: usize) -> Result<js_sys::Object, String> {
    let sketch = sim_engine::map_editor::sketch(map, side)?;
    let object = js_sys::Object::new();
    for (key, value) in [
        ("about", wasm_bindgen::JsValue::from(sketch.about.as_str())),
        ("picture", js_sys::Uint8ClampedArray::from(sketch.picture.as_slice()).into()),
        ("heights", js_sys::Int16Array::from(sketch.heights.as_slice()).into()),
        ("ways", js_sys::Uint8Array::from(sketch.ways.as_slice()).into()),
    ] {
        js_sys::Reflect::set(&object, &key.into(), &value).map_err(|_| "the page takes no answer".to_string())?;
    }
    Ok(object)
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
    let mut options = match parse_options() {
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
    // The tutorial goes on from where the player got to. A test run starts at its first lesson.
    if options.tutorial == Some(None) && options.autotest_seconds.is_none() {
        options.tutorial = Some(sim_engine::tutorial::next_lesson(&sim_engine::settings::load().lessons_done));
    }
    // A saved match brings its own map and settings.
    if let Some(which) = options.resume.clone() {
        #[cfg(not(target_arch = "wasm32"))]
        pollster::block_on(go_on_with(&which, options));
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move { go_on_with(&which, options).await });
        return;
    }
    let map_source = match map_choice(&options) {
        Ok(source) => source,
        Err(message) => return cannot_start(&message),
    };
    let map_ref = map_ref_of(&options);
    if run_report(&options, &map_source, &map_ref) {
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
    if options.spectate.is_some() {
        options.online.get_or_insert_with(app::online::tally_server);
    }
    if options.online.is_some() {
        let join = match online_join(seed, &options) {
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
            Ok((replay, source)) => pollster::block_on(run_windowed(replay.header.seed, options, source, replay.header.map.clone(), Some(replay), None, None)),
            Err(message) => cannot_start(&message),
        }
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    pollster::block_on(run_windowed(seed, options, map_source, map_ref, None, None, None));
    // The browser cannot block while the graphics device starts, so the game starts once it has.
    // A replay is fetched first, from the page (index.html, `simLoadReplay`).
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(async move {
        if let Some(which) = options.replay.clone() {
            match web_replay::load(&which).await.and_then(|bytes| open_replay(&bytes)) {
                Ok((replay, source)) => run_windowed(replay.header.seed, options, source, replay.header.map.clone(), Some(replay), None, None).await,
                Err(message) => cannot_start(&message),
            }
        } else {
            run_windowed(seed, options, map_source, map_ref, None, None, None).await;
        }
    });
}

/// Goes on with a saved match: a file on the desktop, or one of the page's in the browser.
async fn go_on_with(which: &str, mut options: app::options::Options) {
    let opened = load(which).await.and_then(|(saved, kept_replay)| Resume::open(saved, kept_replay, &mut options));
    match opened {
        Ok((resume, source)) => {
            let settings = &resume.saved.settings;
            let (seed, map) = (settings.seed, settings.map.clone());
            run_windowed(seed, options, source, map, None, None, Some(resume)).await;
        }
        Err(message) => cannot_start(&message),
    }
}
