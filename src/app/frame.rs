//! One frame of the match in its window: the snapshots that arrived, the camera, the interface,
//! and the scene drawn.

use std::sync::Arc;
use std::time::Duration;

use sim_engine::settings;
use sim_engine::driver::{SimDriver, TICK_DURATION};
use sim_engine::icons::ICON_ALTITUDE;
use sim_engine::input::feedback::MarkerKind;
use sim_engine::input::orders::{line_cells, pending_builds, placement_cell, placement_is_valid};
use sim_engine::render::instances;
use sim_engine::render::pipeline::{FrameScene, UiFrame};
use sim_engine::render::scene::FrameInputs;
use sim_engine::sim::blueprints::BlueprintId;
use sim_engine::sim::components::{SimId, Team};
use sim_engine::sim::config::TERRAIN_CELL_UNITS;
use sim_engine::sim::world::{PlanStep, PlanStepKind, SensorRangeView, ShieldView, SimSnapshot, UnitPlanView, UnitView};
use sim_engine::ui;

use web_time::Instant;
use winit::event_loop::ActiveEventLoop;

use super::autotest::{Autotest, capture};
use super::game::Game;
use super::hearing::entrance_sound;
use super::interface::{Asked, Shown};
use super::orders::commander_of;
use super::replays::{VaultSave, keep_in_vault, report_vault};
use super::session::player_team;
#[cfg(target_arch = "wasm32")]
use super::page::{ask_before_leaving, log_frame, publish_frame_stats, show_canvas};

/// A match this many ticks in, a minute, is one its player would not want to lose to a stray
/// Ctrl+W.
#[cfg(target_arch = "wasm32")]
const LEAVING_MATTERS_AT: u32 = 600;

/// A great gun shakes the view, and a sound is heard, if fired in the last this many ticks: when
/// a frame takes in more, as back from a hidden tab, the rest is past.
pub const FELT_TICKS: usize = 10;

impl Game {
    pub fn frame(&mut self, target: &ActiveEventLoop) {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        if self.camera.viewport() != [f64::from(size.width), f64::from(size.height)] {
            self.renderer.resize(size.width, size.height);
            self.camera.set_viewport([f64::from(size.width), f64::from(size.height)]);
        }

        let now = Instant::now();
        let frame_time = now - self.last_frame;
        self.last_frame = now;
        let dt = frame_time.as_secs_f64().min(0.1);
        self.preferences.apply(&mut self.renderer, &self.egui_context);
        self.take_snapshots(now);
        self.hands.selection.retain_alive(&self.session.current.units);
        if self.plan.is_match && !self.plan.watching {
            self.hands.selection.retain_own(&self.session.current.units, player_team());
            self.hands.control_groups.retain_own(&self.session.current.units, player_team());
        }
        let alpha = self.session.playback.alpha();
        self.pan(dt);
        let progress = self.steer_test(now);
        self.play_opening(dt);
        // The Heavy Artillery Installation shakes the view as it fires, zoomed in beside it.
        if self.jolt_tick != Some(self.session.current.tick) {
            self.jolt_tick = Some(self.session.current.tick);
            let (focus, zoom) = (self.camera.focus(), self.camera.zoom_from_closest());
            let jolts = self.session.steps().rev().take(FELT_TICKS).map(|(before, now)| sim_engine::render::shake::artillery_jolt(before, now, &self.map.blueprints, focus, zoom));
            let jolt = jolts.fold(0.0, f64::max);
            if jolt > 0.0 && self.preferences.settings.screen_shake {
                self.camera.jolt(jolt);
            }
        }
        self.camera.update(dt, &self.map.heights);
        self.hands.feedback.update(dt);
        self.hear(dt);
        if self.hands.selection.selected().is_empty() {
            self.hands.armed = None;
            if !self.hands.patrol_held {
                self.hands.patrol_points.clear();
            }
        }
        let staged = progress.and_then(|fraction| self.stage_for_capture(fraction));
        // The match kept in the replay vault every so often, and once it ends.
        report_vault(keep_in_vault(&mut self.session, VaultSave::WhenDue));
        self.save_when_due(target);
        let mut asked = Asked { actions: std::mem::take(&mut self.hands.actions), ..Asked::default() };
        let shown = self.show(dt, alpha, staged);
        let ui_frame = self.run_interface(&shown, &mut asked);
        self.carry_out(asked, target);
        let drawn_units_and_shells = self.build_scene(&shown);
        // Measured frame times span from the last frame's end to this one's,
        // so they include the drawable wait from the frame before.
        let previous_acquire = self.renderer.last_acquire();
        self.draw(ui_frame, progress, target);
        self.frames_seen += 1;
        if let Some(test) = self.autotest.as_mut() {
            if Autotest::is_warm(self.frames_seen, progress) {
                test.frame_times.push(frame_time);
                test.work_times.push(frame_time.saturating_sub(previous_acquire));
                test.frames_by_altitude.push((self.camera.altitude(), frame_time));
            }
            test.peak_projectiles = test.peak_projectiles.max(self.session.current.projectiles.len());
            test.peak_instances = test.peak_instances.max(drawn_units_and_shells);
            let played_test_done = (self.plan.testing_scenario() || self.plan.going_on) && progress.is_some_and(|fraction| fraction >= 1.0);
            if played_test_done || self.session.driver.as_ref().is_some_and(SimDriver::is_finished) {
                let result = self.session.driver.take().expect("driver is present").finish();
                test.report(result);
                match self.renderer.gpu_timing() {
                    Some(([terrain, units, water], frames)) => println!("autotest: gpu ms per frame over {frames} frames: terrain {terrain:.2}, units {units:.2}, water {water:.2}"),
                    None => println!("autotest: gpu timing not available on this adapter"),
                }
                target.exit();
            }
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(log) = &self.frame_log {
            log_frame(log, now - self.hands.clock, f64::from(self.session.current.tick) - 1.0 + alpha, now.elapsed());
        }
        self.show_figures();
        #[cfg(target_arch = "wasm32")]
        self.window.request_redraw();
    }

    /// Takes the snapshots whose time has come. The frame draws between the last two.
    /// It may take in several, and what happened in each is shown (`Session::steps`).
    fn take_snapshots(&mut self, now: Instant) {
        self.session.start_frame();
        if let Some(driver) = self.session.driver.as_ref() {
            let mut arrived = false;
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(figures) = &self.watcher.figures {
                for (second, stats) in figures.try_iter() {
                    self.watcher.history.insert(second, stats);
                }
            }
            self.session.playback.frame(now - self.hands.clock);
            while let Some(snapshot) = driver.try_snapshot() {
                let tick = snapshot.tick;
                self.session.playback.arrived(snapshot, tick);
            }
            // A watched match sped up has ticks closer together.
            let interval = TICK_DURATION / driver.speed();
            while let Some(snapshot) = self.session.playback.take(interval) {
                // For the observer's graph, and the summary at the end of a match.
                self.watcher.history.note(&snapshot);
                if self.preferences.settings.world_tally {
                    if let Some(tally) = self.session.tally.as_mut() {
                        tally.note(&snapshot);
                    }
                }
                #[cfg(target_arch = "wasm32")]
                if let Some(counts) = self.session.counts.as_mut() {
                    sim_engine::player_counts::tell(&counts.note(&snapshot, self.guide.as_ref().map_or(0, |guide| guide.step_index() + 1)));
                }
                self.session.show_next(snapshot);
                arrived = true;
            }
            if arrived {
                match (&self.session.current.fog, self.map.fog_side) {
                    (Some(fog), _) => {
                        self.renderer.update_fog(fog);
                        self.fog_cleared = false;
                    }
                    // Seeing everything: no fog anywhere.
                    (None, Some(side)) if !self.fog_cleared => {
                        self.renderer.update_fog(&vec![u8::MAX; side * side]);
                        self.fog_cleared = true;
                    }
                    (None, _) => {}
                }
                let units = &self.session.current.units;
                self.world_scene.motion.retain(|id| units.binary_search_by_key(id, |unit| unit.id).is_ok());
            }
        }
    }

    /// The arrow keys and the window's edges move the camera.
    fn pan(&mut self, dt: f64) {
        let mut pan_x = f64::from(u8::from(self.hands.held_keys[3])) - f64::from(u8::from(self.hands.held_keys[2]));
        let mut pan_y = f64::from(u8::from(self.hands.held_keys[0])) - f64::from(u8::from(self.hands.held_keys[1]));
        // The window's edges pan too, if the player wants, but not under the menu,
        // while selecting, orbiting, or dragging an order.
        if self.preferences.settings.edge_scroll && !self.game_menu.is_open() && self.hands.orbit_key.is_none() && self.hands.order_drag.is_none() && self.hands.selection.drag_box().is_none() && self.window.has_focus() {
            let [edge_x, edge_y] = settings::edge_pan(self.hands.selection.cursor(), self.camera.viewport(), self.window.scale_factor(), self.hands.cursor_inside);
            if pan_x == 0.0 && pan_y == 0.0 {
                (pan_x, pan_y) = (edge_x, edge_y);
            }
        }
        let pan_speed = f64::from(self.preferences.settings.pan_speed);
        self.camera.pan(pan_x * pan_speed, pan_y * pan_speed, dt);
    }

    /// The match's opening moves the camera, and lets the match begin when done.
    fn play_opening(&mut self, dt: f64) {
        if self.opening.pending {
            let followed = if self.plan.watching { None } else { commander_of(&self.session.current, &self.map.blueprints) };
            let is_commander = |unit: &UnitView| unit.blueprint != u16::MAX && self.map.blueprints.get(BlueprintId(unit.blueprint)).is_commander();
            self.opening.begin_if_due(&self.session.current, is_commander, &self.map.heights, followed, [self.map.map_units / 2.0; 2]);
        }
        // Pictures of it are taken a fifteenth of a second apart, however slow the drawing.
        let dt = if self.plan.options.entrance_capture.is_some() { 1.0 / 15.0 } else { dt };
        if self.opening.advance(dt, self.session.online.is_some(), &self.session.current, &mut self.camera, &self.map.heights) {
            if let Some(driver) = &self.session.driver {
                driver.set_paused(false);
            }
        }
    }

    /// Test runs follow a fixed zoom sweep, with the commander selected so that screenshots
    /// show the build menu. How far through the run this frame is.
    fn steer_test(&mut self, now: Instant) -> Option<f64> {
        let mut progress = None;
        if let Some(test) = self.autotest.as_mut() {
            if self.plan.testing_scenario() && test.started.is_none() {
                if let Some(driver) = &self.session.driver {
                    driver.set_paused(false);
                }
            }
            let started = *test.started.get_or_insert(now);
            let fraction = ((now - started).as_secs_f64() / test.duration.as_secs_f64()).min(1.0);
            if test.look_at.is_none() && !self.opening.holds_camera {
                self.camera.set_altitude(Autotest::altitude_at(fraction, self.camera.min_altitude(), self.camera.max_altitude()));
            }
            progress = Some(fraction);
            if self.plan.is_match && !self.autotest_selected {
                if let Some(commander) = commander_of(&self.session.current, &self.map.blueprints) {
                    self.hands.selection.select(vec![commander]);
                    self.autotest_selected = true;
                }
            }
        }
        progress
    }

    /// Screenshots show one of each marker and a queue of builds, since test runs have no clicks:
    /// the match as it is, with those added, when a test run has a screenshot due.
    fn stage_for_capture(&mut self, fraction: f64) -> Option<Arc<SimSnapshot>> {
        let due = self.autotest.as_ref().is_some_and(|test| test.capture_dir.is_some() && test.look_at.is_none() && test.capture_points.first().is_some_and(|&point| fraction >= point));
        if !due {
            return None;
        }
        let mut snapshot = (*self.session.current).clone();
        let own: Vec<SimId> = snapshot.units.iter().filter(|unit| unit.team == player_team()).map(|unit| unit.id).collect();
        if let Some(commander) = commander_of(&snapshot, &self.map.blueprints) {
            let index = snapshot.units.binary_search_by_key(&commander, |unit| unit.id).expect("found in this list");
            let (x, y, z) = (snapshot.units[index].x, snapshot.units[index].y, snapshot.units[index].z);
            let reach = (self.camera.altitude() * 0.15 * 4096.0) as i32;
            let queued = |dx: i32, dy: i32, width: i32| PlanStep {
                kind: PlanStepKind::Build,
                x: x + dx * reach,
                y: y + dy * reach,
                z,
                pending_width: width << 12,
            };
            let steps = vec![queued(1, 1, 0), queued(3, 1, 60), queued(3, -1, 20), queued(1, -2, 20)];
            snapshot.plans.retain(|plan| plan.id != commander);
            let at = snapshot.plans.partition_point(|plan| plan.id < commander);
            snapshot.plans.insert(at, UnitPlanView { id: commander, steps });
            // And a shield dome over the commander, at two-thirds strength.
            let (radius, height) = self.map.blueprints.get(self.map.blueprints.id("shield_generator")).shield.map_or((0, 0), |shield| (shield.radius.to_bits(), shield.height.to_bits()));
            let ground = z - snapshot.units[index].radius;
            snapshot.shields.push(ShieldView { id: commander, team: player_team(), center: [x, y, ground], radius, height, health_permille: 660, up: true, recharging: 0 });
            // Two overlapping radars and a deep scan array, for the coverage outline far out, and
            // a few blips beyond them.
            let unit = |value: i32| value << 12;
            snapshot.sensor_ranges = vec![
                SensorRangeView { center: [x, y], radar: unit(1_600), deep_scan: unit(400) },
                SensorRangeView { center: [x + unit(1_800), y + unit(600)], radar: unit(1_600), deep_scan: 0 },
                SensorRangeView { center: [x + unit(900), y - unit(900)], radar: unit(2_400), deep_scan: unit(800) },
            ];
            snapshot.blips = (0..6).map(|index| [x + unit(2_600 + 120 * index), y + unit(300 * (index % 3)), ground]).collect();
        }
        // Early screenshots show true colors, and later ones the selection's trails.
        if fraction >= 0.2 {
            self.hands.selection.select(own);
        } else {
            self.hands.selection.clear();
        }
        let staged = Arc::new(snapshot);
        self.quick_select.expand("Land Factory");
        // Place a generator at the middle of the screen, to show the preview and grid.
        self.hands.selection.move_cursor([self.camera.viewport()[0] * 0.55, self.camera.viewport()[1] * 0.3]);
        if fraction >= 0.4 {
            // Zoomed out, show how extractors find deposits.
            self.hands.placing = Some(self.map.blueprints.id("mass_extractor"));
            self.hands.line_start = None;
        } else {
            self.hands.placing = Some(self.map.blueprints.id("power_generator"));
            let anchor = [self.camera.viewport()[0] * 0.3, self.camera.viewport()[1] * 0.3];
            self.hands.line_start = self.camera.screen_to_ground(anchor, &self.map.heights).map(|ground| placement_cell(ground, 1));
        }
        let kinds = [
            MarkerKind::Move,
            MarkerKind::AttackMove,
            MarkerKind::Attack,
            MarkerKind::Support,
            MarkerKind::Rally,
            MarkerKind::Build,
            MarkerKind::Rejected,
        ];
        let focus = self.camera.focus();
        for (index, kind) in kinds.into_iter().enumerate() {
            let x = focus[0] + (index as f64 - 3.0) * self.camera.altitude() * 0.12;
            self.hands.feedback.add_marker(kind, [x, focus[1], self.map.heights.height_at(x, focus[1])], None);
        }
        self.hands.feedback.set_label(MarkerKind::AttackMove, "Attack-move: 12 units".to_string());
        Some(staged)
    }

    /// Fills the scene with the match, the opening and what is being placed. How many units and
    /// shells that is.
    fn build_scene(&mut self, shown: &Shown) -> usize {
        let eye = self.camera.eye();
        // Commanders still up in their pods are not drawn.
        let shown_previous = self.opening.flight.as_ref().and_then(|opening| opening.without_hidden(&self.session.previous));
        let shown_current = self.opening.flight.as_ref().and_then(|opening| opening.without_hidden(&self.session.current));
        let previous: &SimSnapshot = shown_previous.as_ref().unwrap_or(&self.session.previous);
        let current: &SimSnapshot = shown_current.as_ref().unwrap_or(&self.session.current);
        self.scene_instances.clear();
        // With commanders left out of the two, one still in the ticks before would seem to die.
        let skipped: &[Arc<SimSnapshot>] = if shown_previous.is_some() || shown_current.is_some() { &[] } else { &self.session.skipped };
        let frame = FrameInputs {
            skipped,
            previous,
            current,
            alpha: shown.alpha,
            eye,
            selected: self.hands.selection.selected(),
            palette: &shown.palette,
            shown: &shown.snapshot,
            // Builders' beams and adjacency wiring are in the world, and only up
            // close: zoomed out to icons, they would be clutter.
            beams: (self.camera.altitude() < ICON_ALTITUDE).then(|| shown.beams.clone()),
            beam_time: shown.beam_time,
            wave_time: self.wave_clock.elapsed().as_secs_f64(),
            ground_cover: self.renderer.quality() == sim_engine::render::pipeline::Quality::High,
        };
        let drawn_units_and_shells = self.world_scene.build(&frame, &self.map_features, &mut self.scene_instances).units_and_shells;
        if let Some(opening) = self.opening.flight.as_mut() {
            opening.build(eye, &shown.palette, &mut self.scene_instances);
            for cue in opening.take_cues() {
                if let Some(sound) = &self.hearing.sound {
                    sound.play(entrance_sound(cue));
                }
            }
        }
        if let Some(blueprint) = self.hands.placing {
            let cell = f64::from(TERRAIN_CELL_UNITS);
            if let Some(spot) = shown.placement_spot {
                let unit = self.map.blueprints.get(blueprint);
                // While Shift-dragging, preview the whole row. Extractors stay where they snapped.
                let spots = match self.hands.line_start {
                    Some(start) if unit.requires_deposit || unit.requires_vent => vec![start],
                    Some(start) => line_cells(start, spot, unit.footprint),
                    None => vec![spot],
                };
                let queued = pending_builds(current);
                let width = f64::from(unit.footprint) * cell;
                let faction = ui::team_faction(current, player_team());
                for spot in spots {
                    let valid = placement_is_valid(&self.map.placement_map(), blueprint, spot, &current.units, &queued);
                    let (center_x, center_y) = (f64::from(spot.0) * cell + width * 0.5, f64::from(spot.1) * cell + width * 0.5);
                    let ground = [center_x, center_y, self.map.heights.height_at(center_x, center_y)];
                    instances::push_ghost(&mut self.scene_instances, &unit.key, faction, ground, width, valid, eye);
                }
            }
        }
        // The template in hand: what is there already is left out.
        for spot in shown.template_spots.iter().filter(|spot| spot.fit != sim_engine::templates::Fit::Standing) {
            let unit = self.map.blueprints.get(spot.blueprint);
            let cell = f64::from(TERRAIN_CELL_UNITS);
            let width = f64::from(unit.footprint) * cell;
            let (x, y) = (f64::from(spot.cell.0) * cell + width * 0.5, f64::from(spot.cell.1) * cell + width * 0.5);
            let ground = [x, y, self.map.heights.height_at(x, y)];
            instances::push_ghost(&mut self.scene_instances, &unit.key, ui::team_faction(current, player_team()), ground, width, spot.fit == sim_engine::templates::Fit::Open, eye);
        }
        drawn_units_and_shells
    }

    /// Draws the scene with the interface over it, and takes the pictures a test run asks for.
    #[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
    fn draw(&mut self, ui_frame: UiFrame, progress: Option<f64>, target: &ActiveEventLoop) {
        let scene = FrameScene {
            camera: &self.camera,
            instances: &self.scene_instances,
            selection_box: self.hands.selection.drag_box(),
            time: self.wave_clock.elapsed().as_secs_f32(),
        };

        self.renderer.begin_ui(&ui_frame);
        // Every frame of the opening, for pictures of it, and then a second of the match.
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(directory) = &self.plan.options.entrance_capture {
            let path = directory.join(format!("entrance_{:04}.bmp", self.opening.frames));
            if let Err(error) = capture(&mut self.renderer, &scene, Some(&ui_frame), &path, false) {
                println!("capture failed: {error}");
            }
            self.opening.frames += 1;
            let last = if self.opening.wanted { ((sim_engine::render::planetfall::CAMERA_SECONDS + 1.0) * 15.0) as u32 } else { 15 };
            if self.opening.frames >= last && !self.opening.pending {
                println!("captured {} frames of the opening in {}", self.opening.frames, directory.display());
                target.exit();
            }
        }
        if let (Some(test), Some(fraction)) = (self.autotest.as_mut(), progress) {
            if test.capture_points.first().is_some_and(|&point| fraction >= point) {
                let point = test.capture_points.remove(0);
                if let Some(directory) = &test.capture_dir {
                    let name = if test.look_at.is_some() { format!("tick_{:05}.bmp", self.session.current.tick) } else { format!("zoom_{:03}.bmp", (point * 100.0) as u32) };
                    let path = directory.join(name);
                    // A fixed view is of the world alone, without the interface.
                    let ui = if test.look_at.is_some() && !self.plan.options.capture_ui { None } else { Some(&ui_frame) };
                    match capture(&mut self.renderer, &scene, ui, &path, self.plan.options.bloom_both) {
                        Ok(()) => println!(
                            "captured {} at altitude {:.0}, {} units, {} projectiles",
                            path.display(), self.camera.altitude(), self.session.current.units.len(), self.session.current.projectiles.len()
                        ),
                        Err(error) => println!("capture failed: {error}"),
                    }
                    // A capture is not part of the frame being measured.
                    self.last_frame = Instant::now();
                }
            }
        }
        self.renderer.render(&scene, Some(&ui_frame));
        #[cfg(target_arch = "wasm32")]
        if self.frames_seen == 0 {
            show_canvas();
        }
        self.renderer.end_ui(ui_frame);
    }

    /// The figures in the window's title, twice a second: the frame rate and what is in view.
    fn show_figures(&mut self) {
        self.title_frames += 1;
        let elapsed = self.title_timer.elapsed();
        if elapsed >= Duration::from_millis(500) {
            let fps = f64::from(self.title_frames) / elapsed.as_secs_f64();
            let tick_ms = self.session.driver.as_ref().map_or(0.0, |driver| f64::from(driver.last_tick_micros()) / 1000.0);
            let blue = self.session.current.units.iter().filter(|unit| unit.team == Team::Blue).count();
            let red = self.session.current.units.len() - blue;
            self.window.set_title(&format!(
                "{} | {fps:.0} FPS | tick {tick_ms:.1} ms | Blue {blue} vs Red {red} visible | {} shells | {} selected | {:?}",
                sim_engine::site::site().name,
                self.session.current.projectiles.len(),
                self.hands.selection.selected().len(),
                self.renderer.backend(),
            ));
            #[cfg(target_arch = "wasm32")]
            {
                let zoom = self.egui_context.zoom_factor();
                let minimap = self.egui_context.data(|data| data.get_temp::<egui::Rect>(egui::Id::unique(sim_engine::minimap::MAP_RECT))).map(|map| map * zoom);
                publish_frame_stats(fps, tick_ms, self.session.current.tick, self.renderer.backend(), minimap, self.session.current.match_result);
            }
            #[cfg(target_arch = "wasm32")]
            ask_before_leaving(self.plan.counts_in_tally() && self.session.current.match_result.is_none() && self.session.current.tick >= LEAVING_MATTERS_AT);
            self.title_timer = Instant::now();
            self.title_frames = 0;
        }
    }
}
