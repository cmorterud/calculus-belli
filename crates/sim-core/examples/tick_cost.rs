//! Plays a fixed battle for a number of ticks and draws nothing, for counting what a tick of the
//! simulation costs under valgrind (scripts/tick_cost.sh, CI's "Simulation speed" job):
//!
//!     cargo run --release -p sim-core --example tick_cost -- <ticks>
//!
//! 1,500 units that cannot die, so that the work stays much the same from tick to tick. It only
//! uses what main has too, because the script builds this same file against main's simulation.

use sim_core::sim::config::SimConfig;
use sim_core::sim::scenario;

fn main() {
    let ticks: u32 = std::env::args().nth(1).and_then(|ticks| ticks.parse().ok()).expect("usage: tick_cost <ticks>");
    let config = SimConfig { invulnerable_units: true, ..SimConfig::default() };
    let battle = scenario::battle(0xBE7C4, 750, config);
    let mut world = battle.world;
    world.advance_tick(&battle.opening_commands);
    while world.current_tick < ticks {
        world.advance_tick(&[]);
    }
    println!("{} units, {} shots, checksum {:016x}", world.units.len(), world.projectiles.len(), world.compute_checksum());
}
