//! Opening a window and running its events: the one place that depends on how winit does either.
//!
//! winit would have a program open its windows from inside the running event loop, which phones
//! need and no platform of this game does. Its older way, one closure over a window that is
//! already open, is marked deprecated, and suits a game whose drawing is set up before the loop.

use std::sync::Arc;

use winit::event::Event;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowAttributes};

#[allow(deprecated)]
pub fn open<T: 'static>(event_loop: &EventLoop<T>, attributes: WindowAttributes) -> Arc<Window> {
    Arc::new(event_loop.create_window(attributes).expect("window opens"))
}

/// Hands every event to `handle`. On the desktop, returns when the game quits. In the browser,
/// returns at once, and the page drives the loop from then on.
#[allow(deprecated)]
pub fn run<T: 'static>(event_loop: EventLoop<T>, handle: impl FnMut(Event<T>, &ActiveEventLoop) + 'static) {
    #[cfg(not(target_arch = "wasm32"))]
    event_loop.run(handle).expect("event loop runs");
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn(handle);
    }
}
