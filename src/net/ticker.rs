//! A steady tick for a page whose tab may be hidden. Browsers slow a hidden page's own timers, in
//! Chrome to one a minute after five minutes, which would have the relay take the player for
//! gone; they leave a worker's alone. So a small worker keeps the time and tells the page.

use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

pub struct Ticker {
    worker: Option<web_sys::Worker>,
    /// The page's own timer, where it cannot have a worker.
    timer: Option<i32>,
    _tick: Closure<dyn FnMut()>,
}

impl Ticker {
    /// Calls `tick` every `ms` milliseconds until dropped.
    pub fn start(ms: i32, tick: impl FnMut() + 'static) -> Self {
        let tick = Closure::<dyn FnMut()>::new(tick);
        let worker = clock_worker(ms).ok();
        let mut timer = None;
        match &worker {
            Some(worker) => worker.set_onmessage(Some(tick.as_ref().unchecked_ref())),
            None => timer = web_sys::window().and_then(|window| window.set_interval_with_callback_and_timeout_and_arguments_0(tick.as_ref().unchecked_ref(), ms).ok()),
        }
        Self { worker, timer, _tick: tick }
    }
}

fn clock_worker(ms: i32) -> Result<web_sys::Worker, JsValue> {
    let source = js_sys::Array::of1(&format!("setInterval(() => postMessage(0), {ms})").into());
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("text/javascript");
    let url = web_sys::Url::create_object_url_with_blob(&web_sys::Blob::new_with_str_sequence_and_options(&source, &options)?)?;
    let worker = web_sys::Worker::new(&url);
    let _ = web_sys::Url::revoke_object_url(&url);
    worker
}

impl Drop for Ticker {
    fn drop(&mut self) {
        if let Some(worker) = &self.worker {
            worker.set_onmessage(None);
            worker.terminate();
        }
        if let (Some(timer), Some(window)) = (self.timer, web_sys::window()) {
            window.clear_interval_with_handle(timer);
        }
    }
}
