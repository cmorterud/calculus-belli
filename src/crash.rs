//! What a crash does in the browser: the page tells the player and sends a report
//! (assets/web/crash-reports.js, which says what goes in one). On desktop a panic goes to the
//! terminal, as in any program.

use wasm_bindgen::prelude::*;

/// Has every panic tell the page, as well as the console. In the simulation's worker, which has
/// no page, the panic's words go to the page as the reason the worker failed (`sim_worker`).
/// It also tells the page that the game has downloaded and started, so that a connection lost
/// after this is not taken for a game that did not load.
pub fn install() {
    if web_sys::window().is_some() {
        let _ = js_sys::Reflect::set(&js_sys::global(), &"simGameStarted".into(), &true.into());
    }
    std::panic::set_hook(Box::new(|info| {
        console_error_panic_hook::hook(info);
        let place = info.location().map(ToString::to_string).unwrap_or_default();
        let said = info.payload().downcast_ref::<&str>().map(ToString::to_string).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "a panic".into());
        let message = format!("{said} at {place}");
        if web_sys::window().is_some() {
            tell("panic", &message, &stack(), 0);
        } else if let Ok(worker) = js_sys::global().dyn_into::<web_sys::DedicatedWorkerGlobalScope>() {
            let _ = worker.post_message(&message.into());
        }
    }));
}

/// Tells the page of a failure: its kind, what it said, where it was, and the match's tick.
pub fn tell(kind: &str, message: &str, place: &str, tick: u32) {
    let Some(page) = js_sys::Reflect::get(&js_sys::global(), &"simCrashed".into()).ok().and_then(|hook| hook.dyn_into::<js_sys::Function>().ok()) else {
        return;
    };
    let _ = page.apply(&JsValue::NULL, &js_sys::Array::of4(&kind.into(), &message.into(), &place.into(), &f64::from(tick).into()));
}

/// The calls that led here, as the browser names them.
fn stack() -> String {
    js_sys::Reflect::get(&js_sys::Error::new(""), &"stack".into()).ok().and_then(|stack| stack.as_string()).unwrap_or_default()
}
