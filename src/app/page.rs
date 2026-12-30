//! What the browser build does with its page beside the match: the pages with no match on them,
//! the figures for test scripts, and saying why a match cannot start.

#[cfg(target_arch = "wasm32")]
use std::time::Duration;

#[cfg(target_arch = "wasm32")]
use sim_engine::sim::blueprints::BlueprintDb;
#[cfg(target_arch = "wasm32")]
use sim_engine::sim::components::Team;
#[cfg(target_arch = "wasm32")]
use sim_engine::sim::world::MatchResult;

/// In the browser, `?units` shows the unit database instead of a game: the page of every unit's
/// numbers, which the game writes from the blueprints built into it, the ones it plays with, so
/// that what the page says is what the game does. Whether it did.
#[cfg(target_arch = "wasm32")]
pub fn show_unit_database() -> bool {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else {
        return false;
    };
    let search = window.location().search().unwrap_or_default();
    let wanted = web_sys::UrlSearchParams::new_with_str(&search).is_ok_and(|params| params.has("units"));
    let Some(document) = window.document().and_then(|document| document.dyn_into::<web_sys::HtmlDocument>().ok()).filter(|_| wanted) else {
        return false;
    };
    let html = sim_engine::unit_database::page(&BlueprintDb::standard());
    if document.open().is_err() || document.write_1(&html).is_err() {
        log::error!("the unit database could not be written");
    }
    let _ = document.close();
    true
}

/// In the browser, `?scenarios` shows the playtest scenarios page instead of a game, written
/// from the scenarios and blueprints built into the game, the ones it plays. Whether it did.
#[cfg(target_arch = "wasm32")]
pub fn show_scenario_page() -> bool {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else {
        return false;
    };
    let search = window.location().search().unwrap_or_default();
    let wanted = web_sys::UrlSearchParams::new_with_str(&search).is_ok_and(|params| params.has("scenarios"));
    let Some(document) = window.document().and_then(|document| document.dyn_into::<web_sys::HtmlDocument>().ok()).filter(|_| wanted) else {
        return false;
    };
    let html = sim_engine::scenario_page::page(&sim_engine::sim::playtest_scenarios::all(), &BlueprintDb::standard());
    if document.open().is_err() || document.write_1(&html).is_err() {
        log::error!("the playtest scenarios page could not be written");
    }
    let _ = document.close();
    true
}

/// The frame rate, the last tick's time, what draws, where the minimap's map is on the page (left,
/// top and side, for scripts/browser_matches.py to give orders on), and once the match is over who won
/// it ("blue", "red" or "draw"), as `window.simEngineStats` on the page, for measuring the browser build from
/// outside (a test script, or the console).
#[cfg(target_arch = "wasm32")]
pub fn publish_frame_stats(fps: f64, tick_ms: f64, tick: u32, backend: wgpu::Backend, minimap: Option<egui::Rect>, result: Option<MatchResult>) {
    let stats = js_sys::Object::new();
    let backend = match backend {
        wgpu::Backend::BrowserWebGpu => "webgpu",
        wgpu::Backend::Gl => "webgl2",
        _ => "other",
    };
    for (key, value) in [("fps", fps.into()), ("tickMs", tick_ms.into()), ("tick", f64::from(tick).into()), ("backend", backend.into())] {
        let _ = js_sys::Reflect::set(&stats, &key.into(), &value);
    }
    if let Some(map) = minimap {
        let _ = js_sys::Reflect::set(&stats, &"minimap".into(), &js_sys::Array::of3(&map.left().into(), &map.top().into(), &map.width().into()));
    }
    if let Some(result) = result {
        let winner = match result {
            MatchResult::Winner(Team::Blue) => "blue",
            MatchResult::Winner(Team::Red) => "red",
            MatchResult::Draw => "draw",
        };
        let _ = js_sys::Reflect::set(&stats, &"result".into(), &winner.into());
    }
    let _ = js_sys::Reflect::set(&js_sys::global(), &"simEngineStats".into(), &stats);
}

/// Where a test script has the frames written down: `window.simEngineFrames`, an array it puts
/// on the page before the game starts (scripts/browser_stutter.py). Nobody else has one.
#[cfg(target_arch = "wasm32")]
pub fn frame_log() -> Option<js_sys::Array> {
    use wasm_bindgen::JsCast;
    js_sys::Reflect::get(&js_sys::global(), &"simEngineFrames".into()).ok()?.dyn_into().ok()
}

/// Writes a frame down as when it began, the moment of the match it shows, in ticks, and how
/// long the page's thread worked on it, times in milliseconds.
#[cfg(target_arch = "wasm32")]
pub fn log_frame(log: &js_sys::Array, began: Duration, shows: f64, worked: Duration) {
    log.push(&js_sys::Array::of3(&(began.as_secs_f64() * 1000.0).into(), &shows.into(), &(worked.as_secs_f64() * 1000.0).into()));
}

/// The first frame is on the canvas: the page's loading picture, which covers it until then so that
/// nobody looks at a black page, goes (index.html, `html.drawn`).
#[cfg(target_arch = "wasm32")]
pub fn show_canvas() {
    if let Some(page) = web_sys::window().and_then(|window| window.document()).and_then(|document| document.document_element()) {
        let _ = page.class_list().add_1("drawn");
    }
}

/// Whether the page asks before it is closed, reloaded or left (index.html, `beforeunload`), for
/// a match that would be lost.
#[cfg(target_arch = "wasm32")]
pub fn ask_before_leaving(ask: bool) {
    let _ = js_sys::Reflect::set(&js_sys::global(), &"simEngineAskBeforeLeaving".into(), &ask.into());
}

/// Why a match cannot start, from options that ask for one that cannot be: a map or scenario
/// that does not exist, or a map that cannot be generated. In a terminal it is printed, and the
/// program exits failing. In the browser, where the page has already put up its loading line
/// and would show it for good, the reason goes on the page in its place.
pub fn cannot_start(message: &str) {
    println!("{message}");
    #[cfg(not(target_arch = "wasm32"))]
    std::process::exit(1);
    #[cfg(target_arch = "wasm32")]
    show_why_it_cannot_start(message);
}

/// The page's loading line (index.html, `#status`) replaced by why the game cannot start, and a
/// link back to the setup. The reason can quote the address, so it goes in as text, never markup.
#[cfg(target_arch = "wasm32")]
pub fn show_why_it_cannot_start(message: &str) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let Some(status) = document.get_element_by_id("status") else {
        return;
    };
    let shown = (|| {
        let reason = document.create_element("p")?;
        reason.set_text_content(Some(&format!("The game cannot start: {message}.")));
        let back = document.create_element("a")?;
        // The page without its options, at its match setup (#play).
        let page = web_sys::window().and_then(|window| window.location().pathname().ok()).unwrap_or_else(|| "./".into());
        back.set_attribute("href", &format!("{page}#play"))?;
        back.set_text_content(Some("Back to the setup"));
        let line = document.create_element("p")?;
        line.append_child(&back)?;
        // One block, so that the page's centering keeps the two lines together.
        let block = document.create_element("div")?;
        block.append_child(&reason)?;
        block.append_child(&line)?;
        status.set_text_content(None);
        status.append_child(&block)?;
        status.set_attribute("role", "alert")
    })();
    if shown.is_err() {
        log::error!("the game cannot start: {message}");
    }
}
