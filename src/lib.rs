//! Deterministic high-scale RTS simulation engine. See `SPECIFICATION.md`.
//!
//! The simulation itself lives in `crates/sim-core` and is re-exported here, so `sim_engine::sim`
//! and `crate::sim` keep working. The balance tooling lives in `crates/sim-balance`, re-exported
//! the same way.

pub use sim_core::VERSION;
pub use sim_core::{ai, ai_strategy, campaign, fuzz, invariants, math, replay, save, sim};
pub use sim_balance::{balance, experimentals, factions, fuzz_runs, own_weapons, price_list, set_pieces, soak, stat_sources};

pub mod alerts;
pub mod announcer;
pub mod audio;
pub mod campaign_panel;
pub mod chat;
pub mod game_menu;
#[cfg(target_arch = "wasm32")]
pub mod crash;
pub mod driver;
pub mod guide;
pub mod hud;
pub mod icons;
pub mod input;
pub mod map_editor;
pub mod match_summary;
pub mod menu_access;
pub mod minimap;
pub mod observer;
pub mod playback;
pub mod player_colors;
pub mod player_counts;
pub mod render;
pub mod replay_vault;
pub mod net;
pub mod saves;
pub mod scenario_page;
pub mod seats;
pub mod settings;
pub mod sim_worker;
pub mod site;
pub mod templates;
pub mod tutorial;
pub mod ui;
pub mod unit_database;
pub mod window;
pub mod world_tally;
