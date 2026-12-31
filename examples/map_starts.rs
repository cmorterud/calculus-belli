//! Prints the page script that says where each map's starts are (`site::map_starts_script`):
//!
//! `cargo run --release --example map_starts > assets/web/map-starts.js`
fn main() {
    print!("{}", sim_engine::site::map_starts_script());
}
