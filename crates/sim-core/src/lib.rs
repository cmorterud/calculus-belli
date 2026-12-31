//! The deterministic simulation core: everything that decides what happens in a match. The game
//! crate (the repository root) draws it, plays it and takes input for it. See `SPECIFICATION.md`.

// No floating-point arithmetic anywhere in the simulation (SPECIFICATION.md §4.1): it can round
// differently across CPUs and compilers. Each module used to opt in on its own.
#![deny(clippy::float_arithmetic)]

/// This build of the simulation: a hash of its source and data (`build.rs`). Builds with the same
/// name play the same match from the same commands.
pub const BUILD: &str = env!("SIM_BUILD");

/// The game's version as people and files see it: the release number and the simulation's build.
pub const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "+", env!("SIM_BUILD"));

pub mod ai;
pub mod ai_strategy;
pub mod campaign;
pub mod fuzz;
pub mod invariants;
pub mod math;
pub mod replay;
pub mod save;
pub mod sim;
pub mod stuck;
