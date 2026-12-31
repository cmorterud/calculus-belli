//! Pictures of fixed views, saved without playing: `--landscape` and `--polish`.

use std::sync::Arc;

use sim_engine::ai::{AiBrain, Difficulty, advance_ai_vs_ai};
use sim_engine::ai_strategy::Strategy;
use sim_engine::driver::TICK_DURATION;
use sim_engine::player_colors::{AllyColors, PlayerColors};
use sim_engine::render::camera::Camera;
use sim_engine::render::instances::{self, InstanceBatches};
use sim_engine::render::links;
use sim_engine::render::pipeline::{FrameScene, Quality, Renderer};
use sim_engine::sim::scenario::MapSource;

#[cfg(not(target_arch = "wasm32"))]
use winit::dpi::LogicalSize;
use winit::event_loop::EventLoop;
use winit::window::WindowAttributes;

use super::autotest::capture;
use super::headless::make_scenario;
use super::map_info::{climate_of, flora_of, read_map};
use super::options::{DEFAULT_SEED, Options, resolve_factions};
use super::page::cannot_start;

/// Saves pictures of the map's land and sea from the views `landscape_views` picks, with no
/// units, scenery, fog, or interface, and the waves stopped at the same moment each time, so
/// that pictures from before and after a change to the shaders can be laid side by side.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_landscape(seed: u64, options: &Options, map_source: &MapSource, directory: &std::path::Path) {
    use sim_engine::render::landscape::landscape_views;
    /// The moment the waves are stopped at, in seconds.
    const WAVE_TIME: f32 = 10.0;
    let scenario = make_scenario(seed, false, map_source, false);
    let map = read_map(map_source, &scenario);
    let climate = climate_of(map_source);
    if let Err(error) = std::fs::create_dir_all(directory) {
        return cannot_start(&format!("cannot make {}: {error}", directory.display()));
    }
    let event_loop = EventLoop::new().expect("event loop starts");
    let window = sim_engine::window::open(&event_loop, WindowAttributes::default().with_title(format!("{} landscape", sim_engine::site::site().name)).with_inner_size(LogicalSize::new(1440.0, 900.0)));
    let size = window.inner_size();
    let mut renderer = Renderer::new(Arc::clone(&window), &map.heights, None);
    renderer.set_water_level(map.water_level);
    renderer.set_climate(&climate);
    if let Some(quality) = options.quality {
        renderer.set_quality(quality);
    }
    if options.bloom {
        renderer.set_bloom(true);
    }
    let instances = InstanceBatches::default();
    for view in landscape_views(&map.heights, f64::from(map.water_level)) {
        let mut camera = Camera::new(map.map_units, [f64::from(size.width.max(1)), f64::from(size.height.max(1))]);
        camera.look_at(view.focus[0], view.focus[1], view.altitude);
        if view.low_angle {
            camera.orbit(0.0, -90.0);
        }
        // The camera eases onto the ground's height under it.
        for _ in 0..100 {
            camera.update(0.1, &map.heights);
        }
        let scene = FrameScene { camera: &camera, instances: &instances, selection_box: None, time: WAVE_TIME };
        let path = directory.join(format!("{}.bmp", view.name));
        match capture(&mut renderer, &scene, None, &path, options.bloom_both) {
            Ok(()) => println!("landscape: {} at ({:.0}, {:.0}), altitude {:.0}", path.display(), view.focus[0], view.focus[1], camera.altitude()),
            Err(error) => println!("landscape: {} failed: {error}", path.display()),
        }
        if options.landscape_frames > 0 {
            match renderer.time_scene(&scene, options.landscape_frames) {
                (Some([terrain, _, water]), wall) => println!("landscape: {} gpu ms per frame: terrain {terrain:.2}, water {water:.2}; whole frame {wall:.2}", view.name),
                (None, wall) => println!("landscape: {} whole frame {wall:.2} ms wall-clock (this adapter cannot time each pass on the graphics card)", view.name),
            }
        }
    }
}

/// One of the fixed views in data/polish_views.toml.
#[cfg(not(target_arch = "wasm32"))]
#[derive(serde::Deserialize)]
struct PolishView {
    pub name: String,
    pub scenario: Option<String>,
    pub map: Option<String>,
    pub seed: Option<u64>,
    pub tick: u32,
    #[serde(default = "one")]
    pub frames: u32,
    #[serde(default = "one")]
    pub every: u32,
    pub look_at: [f64; 3],
    /// Turns and tilts the camera round the point it looks at, as orbiting does: degrees
    /// clockwise from looking north, and degrees down from the horizontal (optional; the usual
    /// view otherwise).
    pub orbit: Option<[f64; 2]>,
    /// Blue's and Red's factions, by their keys in data/factions.toml (optional; the Garrison
    /// Corps for both otherwise).
    pub factions: Option<[String; 2]>,
}

#[cfg(not(target_arch = "wasm32"))]
pub const fn one() -> u32 {
    1
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(serde::Deserialize)]
struct PolishViews {
    pub view: Vec<PolishView>,
}

/// Saves the polish views (data/polish_views.toml): each plays its match or scenario, ticking
/// the simulation here rather than on a clock, and draws the world as the game does
/// (`render::scene`), from a fixed camera, on the view's ticks, with no interface and the waves
/// set by the tick, so that a run before a change and one after give the same moments.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_polish(options: &Options, directory: &std::path::Path) {
    use sim_engine::render::scene::{FrameInputs, WorldScene};
    /// How long before a view's first picture its effects start being followed, in ticks: a
    /// minute, so that craters, smoke, wakes and tracks from just before are there to see.
    const LEAD_TICKS: u32 = 600;
    let views: PolishViews = match toml::from_str(include_str!("../../data/polish_views.toml")) {
        Ok(views) => views,
        Err(error) => return cannot_start(&format!("data/polish_views.toml: {error}")),
    };
    let wanted = |name: &str| options.polish_only.as_ref().is_none_or(|only| only.iter().any(|one| one == name));
    if let Some(only) = &options.polish_only {
        if let Some(unknown) = only.iter().find(|name| views.view.iter().all(|view| &view.name != *name)) {
            return cannot_start(&format!("no polish view named {unknown}"));
        }
    }
    // Opened only if one is wanted: a machine with no screen cannot even start an event loop.
    let window = options.no_window.is_none().then(|| {
        let event_loop = EventLoop::new().expect("event loop starts");
        let window = sim_engine::window::open(&event_loop, WindowAttributes::default().with_title(format!("{} polish", sim_engine::site::site().name)).with_inner_size(LogicalSize::new(1440.0, 900.0)));
        (event_loop, window)
    });
    let size = match (&window, options.no_window) {
        (Some((_, window)), _) => window.inner_size(),
        (None, given) => given.unwrap_or([1440, 900]).into(),
    };
    let mut profiles = Vec::new();
    for view in views.view.iter().filter(|view| wanted(&view.name)) {
        let source = match (&view.scenario, &view.map) {
            (Some(id), None) => match sim_engine::sim::playtest_scenarios::find(id) {
                Some(scenario) => MapSource::Scenario(Arc::new(scenario)),
                None => return cannot_start(&format!("polish view {}: no scenario {id}", view.name)),
            },
            (None, Some(name)) => match sim_engine::sim::maps::bundled(name) {
                Some(map) => MapSource::Map(Arc::new(map)),
                None => return cannot_start(&format!("polish view {}: no map {name}", view.name)),
            },
            _ => return cannot_start(&format!("polish view {} needs a scenario or a map, not both", view.name)),
        };
        let seed = view.seed.unwrap_or(DEFAULT_SEED);
        let scripted = view.scenario.is_some();
        let factions = match resolve_factions(view.factions.as_ref()) {
            Ok(factions) => factions,
            Err(message) => return cannot_start(&format!("polish view {}: {message}", view.name)),
        };
        let scenario = make_scenario(seed, false, &source, false).with_team_factions(factions);
        let map = read_map(&source, &scenario);
        let opening = scenario.opening_commands;
        let mut world = scenario.world;
        let mut brains: Vec<AiBrain> = (0..world.players.len()).map(|player| AiBrain::for_player(&world, sim_engine::sim::components::PlayerId(player as u8), seed, Difficulty::Normal, Strategy::balanced())).collect();
        // A scenario's Blue stands idle and its Red follows its opening orders, as `--scenario`
        // plays them; a map is the match `--watch` shows.
        let mut step = |world: &mut sim_engine::sim::world::SimWorld| {
            if scripted {
                let pending = if world.current_tick == 0 { opening.clone() } else { Vec::new() };
                world.advance_tick(&pending);
            } else {
                advance_ai_vs_ai(world, &mut brains);
            }
        };
        let last = view.tick + view.every.max(1) * view.frames.max(1).saturating_sub(1);
        let lead = view.tick.saturating_sub(LEAD_TICKS);
        while world.current_tick < lead && world.match_result.is_none() {
            step(&mut world);
        }
        let colors = PlayerColors::assign(&world.players);
        let palette = colors.shown(AllyColors::default());
        let mut renderer = match &window {
            Some((_, window)) => Renderer::new(Arc::clone(window), &map.heights, None),
            None => Renderer::offscreen([size.width, size.height], &map.heights, None),
        };
        renderer.set_water_level(map.water_level);
        renderer.set_climate(&climate_of(&source));
        if let Some(quality) = options.quality {
            renderer.set_quality(quality);
        }
        if options.bloom {
            renderer.set_bloom(true);
        }
        let mut camera = Camera::new(map.map_units, [f64::from(size.width.max(1)), f64::from(size.height.max(1))]);
        camera.look_at(view.look_at[0], view.look_at[1], view.look_at[2]);
        if let Some([yaw, pitch]) = view.orbit {
            camera.orbit(yaw.to_radians(), pitch - camera.pitch_degrees());
        }
        // The camera eases onto the ground's height under it.
        for _ in 0..100 {
            camera.update(0.1, &map.heights);
        }
        let out = directory.join(&view.name);
        if let Err(error) = std::fs::create_dir_all(&out) {
            return cannot_start(&format!("cannot make {}: {error}", out.display()));
        }
        let features = map.features(flora_of(&source));
        let mut scene = WorldScene::new(instances::unit_looks(&map.blueprints), &map.heights);
        let mut previous = world.snapshot();
        let mut instances = InstanceBatches::default();
        let mut taken = 0;
        while world.current_tick < last && world.match_result.is_none() {
            step(&mut world);
            let current = world.snapshot();
            let tick = current.tick;
            let eye = camera.eye();
            instances.clear();
            let frame = FrameInputs {
                skipped: &[],
                previous: &previous,
                current: &current,
                alpha: 1.0,
                eye,
                selected: &[],
                palette: &palette,
                shown: &current,
                beams: Some(links::work_beams(&previous, &current, 1.0)),
                beam_time: f64::from(tick) * TICK_DURATION.as_secs_f64(),
                wave_time: f64::from(tick) * TICK_DURATION.as_secs_f64(),
                ground_cover: renderer.quality() == sim_engine::render::pipeline::Quality::High,
            };
            scene.build(&frame, &features, &mut instances);
            let picture = tick >= view.tick && (tick - view.tick).is_multiple_of(view.every.max(1));
            if picture {
                let drawn = FrameScene { camera: &camera, instances: &instances, selection_box: None, time: (f64::from(tick) * TICK_DURATION.as_secs_f64()) as f32 };
                let path = out.join(format!("tick_{tick:05}.bmp"));
                match capture(&mut renderer, &drawn, None, &path, options.bloom_both) {
                    Ok(()) => println!("polish: {} ({} units, {} projectiles)", path.display(), current.units.len(), current.projectiles.len()),
                    Err(error) => println!("polish: {} failed: {error}", path.display()),
                }
                taken += 1;
                if tick == view.tick && options.landscape_frames > 0 {
                    // Against the frame budget (docs/frame-budget.md): 16.7 ms is 60 frames a second.
                    let [width, height] = renderer.picture_size();
                    match renderer.time_scene(&drawn, options.landscape_frames) {
                        (Some([terrain, units, water]), wall) => println!("polish: {} gpu ms per frame: terrain {terrain:.2}, units {units:.2}, water {water:.2}; whole frame {wall:.2} ({:.0} fps at {width}x{height}; budget 16.7 ms)", view.name, 1000.0 / wall.max(0.001)),
                        (None, wall) => println!("polish: {} whole frame {wall:.2} ms ({:.0} fps at {width}x{height}; budget 16.7 ms; wall-clock, this adapter cannot time each pass on the graphics card)", view.name, 1000.0 / wall.max(0.001)),
                    }
                }
                if tick == view.tick && options.profile {
                    let frames = if options.landscape_frames > 0 { options.landscape_frames } else { 20 };
                    profiles.push((view.name.clone(), renderer.profile_scene(&drawn, frames)));
                    println!("polish: {} profiled", view.name);
                }
            }
            previous = current;
        }
        if taken < view.frames {
            println!("polish: {} took {taken} of {} pictures: the match ended at tick {}", view.name, view.frames, world.current_tick);
        }
    }
    if !profiles.is_empty() {
        print!("{}", profile_table(&profiles, [size.width, size.height], options.quality, options.bloom));
    }
}

/// The polish views' profiles as one Markdown table, to paste: wall-clock ms a frame, the median
/// of the frames drawn. `empty` is clearing, submitting and waiting with nothing drawn; each part
/// after it is what drawing it adds on top of the parts to its left, so that they add up to
/// `frame`; each `-feature` column is what turning that one feature off saves from `frame`.
#[cfg(not(target_arch = "wasm32"))]
fn profile_table(profiles: &[(String, sim_engine::render::pipeline::Profile)], size: [u32; 2], quality: Option<Quality>, bloom: bool) -> String {
    use sim_engine::render::pipeline::{PROFILE_FEATURES, PROFILE_PARTS};
    use std::fmt::Write;
    let mut table = format!(
        "\nprofile: wall-clock ms a frame at {}x{}, quality {}, bloom {}; parts add up to frame, -x is what turning x off saves\n\n| view | frame | empty |",
        size[0],
        size[1],
        if quality == Some(Quality::Low) { "low" } else { "high" },
        if bloom { "on" } else { "off" },
    );
    for (name, _) in PROFILE_PARTS {
        let _ = write!(table, " {name} |");
    }
    for name in PROFILE_FEATURES {
        let _ = write!(table, " {name} |");
    }
    table.push_str("\n|---|");
    table.push_str(&"---:|".repeat(2 + PROFILE_PARTS.len() + PROFILE_FEATURES.len()));
    table.push('\n');
    for (name, profile) in profiles {
        let _ = write!(table, "| {name} | {:.2} | {:.2} |", profile.frame, profile.empty);
        for cost in profile.parts {
            let _ = write!(table, " {cost:.2} |");
        }
        for save in profile.saves {
            match save {
                Some(save) => {
                    let _ = write!(table, " {save:.2} |");
                }
                None => table.push_str(" - |"),
            }
        }
        table.push('\n');
    }
    table
}
