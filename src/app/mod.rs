//! The program's own parts: what it was started with, the match in its window, and the runs
//! without one. The library beside it holds everything else.

pub mod autotest;
pub mod game;
pub mod headless;
pub mod map_choice;
pub mod map_info;
pub mod online;
pub mod options;
pub mod orders;
pub mod page;
#[cfg(not(target_arch = "wasm32"))]
pub mod pictures;
pub mod replays;
pub mod reports;
pub mod session;
#[cfg(not(target_arch = "wasm32"))]
pub mod set_pieces;
