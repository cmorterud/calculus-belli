//! `--set-pieces`: the staged animations of the README and the website.

use std::sync::Arc;

use sim_engine::ai::ai_commands;
use sim_engine::audio::{self, SoundTargets, Synth};
use sim_engine::icons::ICON_ALTITUDE;
use sim_engine::math::fp::{Fp, Vec2Fp};
use sim_engine::player_colors::{AllyColors, PlayerColors};
use sim_engine::render::camera::{Camera, HeightField};
use sim_engine::render::instances::{self, InstanceBatches};
use sim_engine::render::links;
use sim_engine::render::pipeline::{FrameScene, Renderer, UiFrame};
use sim_engine::render::planetfall::{self, Planetfall};
use sim_engine::sim::blueprints::{BlueprintDb, BlueprintId};
use sim_engine::sim::components::Team;
use sim_engine::sim::scenario::MapSource;
use sim_engine::sim::world::SimSnapshot;
use sim_engine::ui;

use winit::event_loop::EventLoop;
use winit::window::WindowAttributes;

use super::autotest::capture;
use super::hearing::{entrance_sound, with_listener};
use super::map_info::{climate_of, flora_of, read_map};
use super::options::{DEFAULT_SEED, Options};
use super::page::cannot_start;

/// Saves the set pieces' frames (data/set_pieces.toml, `sim_engine::set_pieces`): each plays its
/// scenario with both sides fighting if it says, fires its launches on their ticks, and draws the
/// world as the game does from the camera on its path, at fixed fractions of a tick, with no
/// interface, so that every run gives the same frames. Frames are `frame_00000.bmp` and on, in
/// `<dir>/<name>/`, and what the game would sound like over them, without its score, is
/// `<dir>/<name>.wav`.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_set_pieces(options: &Options, directory: &std::path::Path) {
    use sim_engine::render::scene::{FrameInputs, WorldScene};
    use sim_engine::set_pieces::{self, CameraKey, OrderKind, Side, TICKS_PER_SECOND};
    use sim_engine::sim::commands::SimCommand;
    use sim_engine::sim::components::Team;
    /// As the polish views: effects are followed from a minute before the first frame.
    const LEAD_TICKS: u32 = 600;
    // The README's, unless a file is given, such as the trailer's (data/trailer.toml).
    let mut pieces = match &options.set_pieces_file {
        None => set_pieces::all(),
        Some(path) => match std::fs::read_to_string(path).map_err(|error| error.to_string()).and_then(|text| set_pieces::read(&text)) {
            Ok(pieces) => pieces,
            Err(problem) => return cannot_start(&format!("{}: {problem}", path.display())),
        },
    };
    let wanted = |name: &str| options.set_pieces_only.as_ref().is_none_or(|only| only.iter().any(|one| one == name));
    if let Some(only) = &options.set_pieces_only {
        if let Some(unknown) = only.iter().find(|name| pieces.iter().all(|piece| &piece.name != *name)) {
            return cannot_start(&format!("no set piece named {unknown}"));
        }
    }
    if let Some(problem) = pieces.iter().filter(|piece| wanted(&piece.name)).flat_map(set_pieces::SetPiece::problems).next() {
        return cannot_start(&format!("set pieces: {problem}"));
    }
    if let Some(tick) = options.set_pieces_still {
        pieces = pieces.iter().map(|piece| piece.still(tick)).collect();
    }
    let fps = options.set_pieces_fps.unwrap_or(20.0);
    let event_loop = EventLoop::new().expect("event loop starts");
    let [width, height] = options.set_pieces_size.unwrap_or([1440, 900]);
    let window = sim_engine::window::open(&event_loop, WindowAttributes::default().with_title(format!("{} set pieces", sim_engine::site::site().name)).with_inner_size(winit::dpi::PhysicalSize::new(width, height)));
    let size = window.inner_size();
    for piece in pieces.iter().filter(|piece| wanted(&piece.name)) {
        // A map's own looks (climate, trees, rocks) go with it, on a map.
        let source = match piece.map_data() {
            Some(map) => MapSource::Map(Arc::new(map)).teams(piece.played.as_ref().map_or(1, |played| played.per_team)).expect("checked above"),
            None => MapSource::Scenario(Arc::new(piece.playtest().expect("checked above"))),
        };
        let scenario = piece.scenario(DEFAULT_SEED).expect("checked above");
        let map = read_map(&source, &scenario);
        let opening = scenario.opening_commands;
        let mut world = scenario.world;
        let team_of = |side: Side| if side == Side::Blue { Team::Blue } else { Team::Red };
        // A side's units of some kinds (all its mobile units if none), or its structures.
        let pick = |world: &sim_engine::sim::world::SimWorld, side: Side, kinds: &[String], structures: bool| -> Vec<_> {
            let wanted: Vec<u16> = kinds.iter().filter_map(|key| world.blueprints.find(key)).map(|id| id.0).collect();
            world.snapshot().units.iter().filter(|unit| unit.team == team_of(side) && unit.is_structure == structures && (wanted.is_empty() || wanted.contains(&unit.blueprint))).map(|unit| unit.id).collect()
        };
        let point = |at: [i32; 2]| Vec2Fp::new(Fp::from_num(at[0]), Fp::from_num(at[1]));
        let mut brains = piece.played.as_ref().map(|played| played.brains(&world)).unwrap_or_default();
        let mut step = |world: &mut sim_engine::sim::world::SimWorld| {
            let tick = world.current_tick;
            let mut pending = if tick == 0 { opening.clone() } else { Vec::new() };
            for order in piece.order.iter().filter(|order| order.tick == tick) {
                let units = pick(world, order.side, &order.units, false);
                let goal = point(order.at);
                let queued = order.queued;
                pending.push(match order.kind {
                    OrderKind::Move if queued => SimCommand::QueueMove { units, goal, attack: false },
                    OrderKind::Move => SimCommand::Move { units, goal },
                    OrderKind::AttackMove if queued => SimCommand::QueueMove { units, goal, attack: true },
                    OrderKind::AttackMove => SimCommand::AttackMove { units, goal },
                    OrderKind::SpreadAttack => SimCommand::SpreadAttack { units, goal, queued },
                    OrderKind::FormationMove => SimCommand::FormationMove { units, goal, attack: true, queued },
                    OrderKind::Patrol => SimCommand::Patrol { units, points: std::iter::once(order.at).chain(order.via.iter().copied()).map(point).collect(), queued },
                });
            }
            for launch in piece.launch.iter().filter(|launch| launch.tick == tick) {
                pending.push(SimCommand::AttackGround { units: pick(world, Side::Blue, &[], true), point: point(launch.at) });
            }
            pending.extend(ai_commands(world, &mut brains).into_iter().map(|given| given.command));
            world.advance_tick(&pending);
        };
        let lead = piece.start.saturating_sub(LEAD_TICKS);
        while world.current_tick < lead && world.match_result.is_none() {
            step(&mut world);
        }
        let colors = PlayerColors::assign(&world.players);
        let palette = colors.shown(AllyColors::default());
        let mut renderer = Renderer::new(Arc::clone(&window), &map.heights, None);
        renderer.set_water_level(map.water_level);
        renderer.set_climate(&climate_of(&source));
        if let Some(quality) = options.quality {
            renderer.set_quality(quality);
        }
        if options.bloom {
            renderer.set_bloom(true);
        }
        let mut camera = Camera::new(map.map_units, [f64::from(size.width.max(1)), f64::from(size.height.max(1))]);
        // The middle of what each followed key follows, eased so that the camera glides as units
        // fall or break away rather than jumping, keyed by the key's index.
        let mut followed: Vec<Option<[f64; 2]>> = vec![None; piece.camera.len()];
        let mut place = |camera: &mut Camera, tick: f64, snapshot: &sim_engine::sim::world::SimSnapshot, blueprints: &sim_engine::sim::blueprints::BlueprintDb, dt: f64| {
            for (index, key) in piece.camera.iter().enumerate() {
                let Some(follow) = &key.follow else { continue };
                let wanted: Vec<u16> = follow.units.iter().filter_map(|unit| blueprints.find(unit)).map(|id| id.0).collect();
                let middle = if follow.side == Side::Fight {
                    fight_focus(snapshot, blueprints)
                } else {
                    let (mut x, mut y, mut n) = (0.0, 0.0, 0.0);
                    for unit in snapshot.units.iter().filter(|unit| unit.team == team_of(follow.side) && !unit.is_structure && (wanted.is_empty() || wanted.contains(&unit.blueprint))) {
                        x += f64::from(unit.x);
                        y += f64::from(unit.y);
                        n += 1.0;
                    }
                    (n > 0.0).then(|| [x / n / 4096.0, y / n / 4096.0])
                };
                if let Some(middle) = middle {
                    let ease = 1.0 - (-dt / 0.8).exp();
                    followed[index] = Some(followed[index].map_or(middle, |was| [was[0] + (middle[0] - was[0]) * ease, was[1] + (middle[1] - was[1]) * ease]));
                }
            }
            let ground = |key: &CameraKey| {
                let index = piece.camera.iter().position(|other| std::ptr::eq(other, key)).expect("one of the piece's keys");
                let base = if key.follow.is_some() { followed[index].unwrap_or([0.0, 0.0]) } else { [0.0, 0.0] };
                [base[0] + key.look_at[0], base[1] + key.look_at[1]]
            };
            let (at, altitude, yaw, pitch) = piece.camera_at(tick, ground);
            camera.look_at(at[0], at[1], altitude);
            camera.set_view(yaw, pitch);
        };
        place(&mut camera, f64::from(piece.start), &world.snapshot(), &world.blueprints, 10.0);
        // Where the planetfall's own camera comes to rest, to go on from there.
        let rest = [camera.focus()[0], camera.focus()[1], camera.altitude()];
        // The camera eases onto the ground's height under it.
        for _ in 0..100 {
            camera.update(0.1, &map.heights);
        }
        let out = directory.join(&piece.name);
        if let Err(error) = std::fs::create_dir_all(&out) {
            return cannot_start(&format!("cannot make {}: {error}", out.display()));
        }
        let features = map.features(flora_of(&source));
        let mut scene = WorldScene::new(instances::unit_looks(&map.blueprints), &map.heights);
        let mut instances = InstanceBatches::default();
        let mut previous = world.snapshot();
        let mut current = previous.clone();
        let mut saved = 0usize;
        let mut sound = Recorder::new(fps);
        let mut overlay = piece.icons.then(|| Overlay::new(size.width, size.height));
        // The commanders come down before the first tick, and their pods stay open after it.
        let mut flight = None;
        if piece.planetfall {
            let is_commander = |unit: &sim_engine::sim::world::UnitView| unit.blueprint != u16::MAX && world.blueprints.get(BlueprintId(unit.blueprint)).is_commander();
            flight = Planetfall::new(&current, is_commander, &map.heights, None, [map.map_units / 2.0; 2]);
            for index in 0..(planetfall::CAMERA_SECONDS * fps) as usize {
                let Some(opening) = flight.as_mut() else { break };
                opening.advance(1.0 / fps);
                if let Some(shot) = opening.shot(&camera, rest) {
                    camera.look_at(shot.focus[0], shot.focus[1], shot.altitude);
                    camera.set_view(shot.yaw, Some(shot.pitch));
                }
                camera.update(1.0 / fps, &map.heights);
                instances.clear();
                let hidden = opening.without_hidden(&current);
                let shown = hidden.as_ref().unwrap_or(&current);
                let time = index as f64 / fps - planetfall::CAMERA_SECONDS;
                let frame = FrameInputs { skipped: &[], previous: shown, current: shown, alpha: 1.0, eye: camera.eye(), selected: &[], palette: &palette, shown, beams: None, beam_time: 0.0, wave_time: time, ground_cover: renderer.quality() == sim_engine::render::pipeline::Quality::High };
                if !options.set_pieces_sound {
                    scene.build(&frame, &features, &mut instances);
                }
                // Its cues, heard below, come of building it.
                opening.build(camera.eye(), &palette, &mut instances);
                for cue in opening.take_cues() {
                    sound.synth.play(entrance_sound(cue));
                }
                sound.frame(&current, &world.blueprints, &camera, &map.heights, f64::from(map.water_level));
                if options.set_pieces_sound {
                    continue;
                }
                let drawn = FrameScene { camera: &camera, instances: &instances, selection_box: None, time: time as f32 };
                let path = out.join(format!("frame_{saved:05}.bmp"));
                if let Err(error) = capture(&mut renderer, &drawn, None, &path, false) {
                    println!("set piece: {} failed: {error}", path.display());
                }
                saved += 1;
            }
        }
        let seconds = |time: f64| time / TICKS_PER_SECOND;
        'frames: for time in piece.frame_ticks(fps) {
            // A frame at `time` is drawn between the ticks either side of it. The ticks before
            // it that no frame falls between are drawn too, unseen, so that smoke, craters and
            // wrecks carry on as they do in the game.
            let wanted_tick = (time.ceil() as u32).max(1);
            while current.tick < wanted_tick {
                if world.match_result.is_some() {
                    break 'frames;
                }
                step(&mut world);
                previous = std::mem::replace(&mut current, world.snapshot());
                if current.tick < wanted_tick {
                    let at = f64::from(current.tick);
                    place(&mut camera, at, &current, &world.blueprints, TICKS_PER_SECOND.recip());
                    camera.update(TICKS_PER_SECOND.recip(), &map.heights);
                    instances.clear();
                    let frame = FrameInputs { skipped: &[], previous: &previous, current: &current, alpha: 1.0, eye: camera.eye(), selected: &[], palette: &palette, shown: &current, beams: Some(links::work_beams(&previous, &current, 1.0)), beam_time: seconds(at), wave_time: seconds(at), ground_cover: renderer.quality() == sim_engine::render::pipeline::Quality::High };
                    if !options.set_pieces_sound {
                        scene.build(&frame, &features, &mut instances);
                    }
                }
            }
            let alpha = (time - f64::from(previous.tick)).clamp(0.0, 1.0);
            place(&mut camera, time, &current, &world.blueprints, piece.speed / fps);
            if let Some(jolt) = sound.jolt(&previous, &current, &world.blueprints, &camera) {
                camera.jolt(jolt);
            }
            camera.update(piece.speed / fps, &map.heights);
            instances.clear();
            let frame = FrameInputs { skipped: &[], previous: &previous, current: &current, alpha, eye: camera.eye(), selected: &[], palette: &palette, shown: &current, beams: Some(links::work_beams(&previous, &current, alpha)), beam_time: seconds(time), wave_time: seconds(time), ground_cover: renderer.quality() == sim_engine::render::pipeline::Quality::High };
            if !options.set_pieces_sound {
                scene.build(&frame, &features, &mut instances);
            }
            if let Some(opening) = flight.as_mut() {
                opening.advance(piece.speed / fps);
                opening.build(camera.eye(), &palette, &mut instances);
            }
            sound.events(&previous, &current, &world.blueprints, &camera, &map.heights, f64::from(map.water_level));
            sound.frame(&current, &world.blueprints, &camera, &map.heights, f64::from(map.water_level));
            if options.set_pieces_sound {
                continue;
            }
            let drawn = FrameScene { camera: &camera, instances: &instances, selection_box: None, time: seconds(time) as f32 };
            let icons = overlay.as_mut().map(|overlay| overlay.frame(&camera, &current, &world.blueprints, &palette));
            if let Some(icons) = &icons {
                renderer.begin_ui(icons);
            }
            let path = out.join(format!("frame_{saved:05}.bmp"));
            if let Err(error) = capture(&mut renderer, &drawn, icons.as_ref(), &path, false) {
                println!("set piece: {} failed: {error}", path.display());
            }
            if let Some(icons) = icons {
                renderer.end_ui(icons);
            }
            saved += 1;
        }
        if let Err(error) = sound.save(&directory.join(format!("{}.wav", piece.name))) {
            println!("set piece: no sound of {}: {error}", piece.name);
        }
        println!("set piece: {} saved {saved} frames in {} (ticks {} to {}, {} units at the end)", piece.name, out.display(), piece.start, current.tick, current.units.len());
    }
}

/// What the game sounds like over a set piece, a frame of film at a time: everything but the
/// score, which one track plays under a whole film.
#[cfg(not(target_arch = "wasm32"))]
struct Recorder {
    synth: Synth,
    movement: audio::Movement,
    heard_tick: Option<u32>,
    jolt_tick: Option<u32>,
    /// How many frames of film, and how long each is, in samples.
    filmed: usize,
    samples_a_frame: f64,
    samples: Vec<[f32; 2]>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Recorder {
    const RATE: u32 = 48_000;

    fn new(fps: f64) -> Self {
        Self { synth: Synth::new(Self::RATE as f32), movement: audio::Movement::default(), heard_tick: None, jolt_tick: None, filmed: 0, samples_a_frame: f64::from(Self::RATE) / fps, samples: Vec::new() }
    }

    /// How hard the view shakes, if a new tick has fired a great gun nearby.
    fn jolt(&mut self, previous: &SimSnapshot, current: &SimSnapshot, blueprints: &BlueprintDb, camera: &Camera) -> Option<f64> {
        if self.jolt_tick.replace(current.tick) == Some(current.tick) {
            return None;
        }
        Some(sim_engine::render::shake::artillery_jolt(previous, current, blueprints, camera.focus(), camera.zoom_from_closest())).filter(|&jolt| jolt > 0.0)
    }

    /// Starts what a new tick makes heard.
    fn events(&mut self, previous: &SimSnapshot, current: &SimSnapshot, blueprints: &BlueprintDb, camera: &Camera, heights: &HeightField, sea: f64) {
        if self.heard_tick.replace(current.tick) != Some(current.tick) {
            for event in with_listener(camera, heights, sea, |listener| audio::scene_events(previous, current, blueprints, listener)) {
                self.synth.play(event);
            }
        }
    }

    /// Plays on for one frame of film.
    fn frame(&mut self, current: &SimSnapshot, blueprints: &BlueprintDb, camera: &Camera, heights: &HeightField, sea: f64) {
        self.movement.update(current);
        let beds = with_listener(camera, heights, sea, |listener| audio::scene_levels(current, &self.movement, blueprints, listener));
        let targets = SoundTargets { beds, volume: sim_engine::settings::Settings::default().master_gain(), ..SoundTargets::default() };
        self.filmed += 1;
        let until = (self.filmed as f64 * self.samples_a_frame).round() as usize;
        while self.samples.len() < until {
            self.samples.push(self.synth.next_frame(&targets));
        }
    }

    fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        std::fs::write(path, audio::wav(&self.samples, Self::RATE))
    }
}

/// The map's icons, drawn over a set piece as the game draws them zoomed out.
#[cfg(not(target_arch = "wasm32"))]
struct Overlay {
    context: egui::Context,
    size: [u32; 2],
    scale: f32,
}

#[cfg(not(target_arch = "wasm32"))]
impl Overlay {
    fn new(width: u32, height: u32) -> Self {
        let context = egui::Context::default();
        ui::install_fonts(&context);
        ui::install_style(&context);
        // Larger in the picture than on a screen, for films watched small.
        let scale = height as f32 / 900.0;
        Self { context, size: [width, height], scale }
    }

    fn frame(&mut self, camera: &Camera, current: &SimSnapshot, blueprints: &BlueprintDb, palette: &sim_engine::player_colors::Palette) -> UiFrame {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(self.size[0] as f32 / self.scale, self.size[1] as f32 / self.scale));
        let mut input = egui::RawInput { screen_rect: Some(screen), ..egui::RawInput::default() };
        input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(self.scale);
        let output = self.context.run_pass(input, |ctx| {
            palette.clone().store(ctx);
            if camera.altitude() >= ICON_ALTITUDE {
                ui::world_overlay(ctx, camera, current, &[], blueprints, self.scale);
            }
        });
        UiFrame {
            primitives: self.context.tessellate(output.shapes, output.pixels_per_point),
            textures: output.textures_delta,
            screen: egui_wgpu::ScreenDescriptor { size_in_pixels: self.size, pixels_per_point: output.pixels_per_point },
        }
    }
}

/// Where a set piece's two sides are fighting: the middle of the units and structures with an
/// enemy within `FIGHT_REACH`, or before any are, halfway between the closest two. Aircraft count
/// only where nothing on the ground or at sea is fighting yet, so that a few planes deep over
/// the enemy do not pull the camera off the battle line.
#[cfg(not(target_arch = "wasm32"))]
fn fight_focus(snapshot: &sim_engine::sim::world::SimSnapshot, blueprints: &BlueprintDb) -> Option<[f64; 2]> {
    const FIGHT_REACH: f64 = 700.0;
    let surface = |unit: &&sim_engine::sim::world::UnitView| unit.blueprint == u16::MAX || !blueprints.get(BlueprintId(unit.blueprint)).is_air();
    let at = |unit: &sim_engine::sim::world::UnitView| [f64::from(unit.x) / 4096.0, f64::from(unit.y) / 4096.0];
    let distance2 = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2);
    let focus = |only_surface: bool| {
        let side = |team: Team| -> Vec<[f64; 2]> { snapshot.units.iter().filter(|unit| unit.team == team && (!only_surface || surface(unit))).map(at).collect() };
        let (blue, red) = (side(Team::Blue), side(Team::Red));
        let (mut sum, mut n, mut closest) = ([0.0, 0.0], 0.0, (f64::MAX, [0.0, 0.0]));
        for (mine, theirs) in [(&blue, &red), (&red, &blue)] {
            for &a in mine {
                let mut near = f64::MAX;
                for &b in theirs {
                    let d = distance2(a, b);
                    near = near.min(d);
                    if d < closest.0 {
                        closest = (d, [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]);
                    }
                }
                if near <= FIGHT_REACH * FIGHT_REACH {
                    sum = [sum[0] + a[0], sum[1] + a[1]];
                    n += 1.0;
                }
            }
        }
        (n > 0.0).then(|| [sum[0] / n, sum[1] / n]).ok_or((closest.0 < f64::MAX).then_some(closest.1))
    };
    match focus(true) {
        Ok(fighting) => Some(fighting),
        Err(surface_closest) => focus(false).ok().or(surface_closest),
    }
}
