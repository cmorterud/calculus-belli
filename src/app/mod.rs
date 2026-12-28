//! The program's own parts: what it was started with, the match in its window, and the runs
//! without one. The library beside it holds everything else.
//!
//! `options` and `map_choice` read what was asked for, and `plan` works out what is played.
//! `game` is the match in its window: `hands` for the mouse and keys, `frame` for each frame,
//! `hearing` for what is heard, `interface` for what egui draws, `actions` for what its buttons do.

pub mod actions;
pub mod autotest;
pub mod frame;
pub mod game;
pub mod hands;
pub mod headless;
pub mod hearing;
pub mod interface;
pub mod map_choice;
pub mod map_info;
pub mod online;
pub mod opening;
pub mod options;
pub mod orders;
pub mod page;
#[cfg(not(target_arch = "wasm32"))]
pub mod pictures;
pub mod plan;
pub mod preferences;
pub mod replays;
pub mod reports;
pub mod saves;
pub mod session;
#[cfg(not(target_arch = "wasm32"))]
pub mod set_pieces;
