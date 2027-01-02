//! The interface over the match, as egui draws it: the marks on the map, the pointer, and the
//! panels for whoever plays or watches.

use std::sync::Arc;

use sim_engine::{audio, ui};
use sim_engine::campaign_panel::CampaignAction;
use sim_engine::driver::SimDriver;
use sim_engine::game_menu::{MenuAction, MenuOptions};
use sim_engine::input::orders::{PendingBuild, RightClick, free_deposits, pending_builds, placement_is_valid, placement_target, site_position};
use sim_engine::render::{links, planetfall};
use sim_engine::render::pipeline::UiFrame;
use sim_engine::sim::blueprints::BlueprintId;
use sim_engine::sim::components::{MoveClass, SimId};
use sim_engine::sim::config::TERRAIN_CELL_UNITS;
use sim_engine::sim::world::SimSnapshot;
use sim_engine::templates::Fit;
use sim_engine::tutorial::{Seen, TutorialAction, View};
use sim_engine::ui::{ArmedOrder, OrderHandle, PlacementSite, UiAction};

use super::game::Game;
use super::frame::FELT_TICKS;
use super::online::{online_banner, online_match_end_window};
use super::orders::{pending_without, template_spots};
use super::session::player_team;

/// How long the Shift view of everyone's orders takes to fade after letting go, in seconds.
const ORDERS_FADE_SECONDS: f64 = 1.0;

/// What this frame shows, worked out once for the interface and the scene.
pub struct Shown {
    pub snapshot: Arc<SimSnapshot>,
    /// How far the frame is from the previous snapshot to this one.
    pub alpha: f64,
    pub selected: Vec<SimId>,
    trails: Vec<ui::TrailLeg>,
    pub beams: Vec<links::WorkBeam>,
    pub beam_time: f64,
    pending: Vec<PendingBuild>,
    /// Icons for moving orders, while Shift shows them, and the one under the cursor.
    handles: Vec<OrderHandle>,
    hovered_handle: Option<usize>,
    /// Where the structure being placed would go.
    pub placement_spot: Option<(u32, u32)>,
    /// Every structure a click would place: the one in hand or its row, or the template's.
    pub placement_sites: Vec<PlacementSite>,
    grid_lines: Vec<([f64; 3], [f64; 3])>,
    open_deposits: Vec<[f64; 3]>,
    snapped_deposit: Option<[f64; 3]>,
    group_rows: Vec<(usize, Vec<SimId>)>,
    game_paused: bool,
    nuclear_missiles: Vec<[f64; 3]>,
    pub palette: sim_engine::player_colors::Palette,
    pixels_per_point: f32,
}

/// What the player asked for with the interface this frame.
#[derive(Default)]
pub struct Asked {
    pub actions: Vec<UiAction>,
    pub menu: Vec<MenuAction>,
    pub lessons: Vec<TutorialAction>,
    pub campaign: Vec<CampaignAction>,
    /// The match summary's title, if it shows, for the page's screen reader mirror.
    pub summary_title: Option<&'static str>,
}

impl Game {
    /// Works out what the frame shows. A test run's screenshots show `staged` instead of the
    /// match's own snapshot.
    pub fn show(&mut self, dt: f64, alpha: f64, staged: Option<Arc<SimSnapshot>>) -> Shown {
        self.camera.set_pixels_per_point(self.window.scale_factor());
        // Points on the interface, which the interface size scales.
        let pixels_per_point = self.window.scale_factor() as f32 * self.preferences.ui_scale;
        let snapshot = staged.unwrap_or_else(|| Arc::clone(&self.session.current));
        let selected = self.hands.selection.selected().to_vec();
        if let Some(tutorial) = self.tutorial.as_mut() {
            tutorial.update(&Seen { snapshot: &snapshot, selected: &selected, db: &self.map.blueprints, focus: self.camera.focus(), altitude: self.camera.altitude() });
            if self.preferences.settings.lessons_done != tutorial.finished() {
                self.preferences.settings.lessons_done = tutorial.finished().to_vec();
            }
            let hold = tutorial.holds_clock();
            if hold != self.lesson_held {
                self.lesson_held = hold;
                if let Some(driver) = &self.session.driver {
                    driver.set_paused(hold);
                }
            }
        }
        let mut trails = if self.plan.is_match { ui::build_trails(&self.session.previous, &snapshot, alpha, &selected) } else { Vec::new() };
        ui::estimate_arrivals(&mut trails, &snapshot, &self.map.blueprints);
        self.orders_view_strength = if self.hands.shift_held {
            1.0
        } else {
            (f64::from(self.orders_view_strength) - dt / ORDERS_FADE_SECONDS).max(0.0) as f32
        };
        if self.plan.is_match && self.orders_view_strength > 0.0 {
            trails.extend(ui::other_units_trails(&self.session.previous, &snapshot, alpha, &selected, self.orders_view_strength));
        }
        let beams = if self.plan.is_match { links::work_beams(&self.session.previous, &snapshot, alpha) } else { Vec::new() };
        let beam_time = self.hands.now();
        let pending = match &self.hands.order_drag {
            Some((handle, _)) => pending_without(pending_builds(&snapshot), handle),
            None => pending_builds(&snapshot),
        };
        // Icons for moving orders, while Shift shows them.
        let handles = if self.plan.is_match && self.orders_view_strength > 0.0 { ui::order_handles(&snapshot) } else { Vec::new() };
        let can_grab = self.hands.shift_held && self.hands.armed.is_none() && self.hands.placing.is_none() && self.hands.template.is_none() && self.hands.order_drag.is_none();
        let hovered_handle = if can_grab { ui::handle_under_cursor(&handles, &self.camera, self.hands.selection.cursor(), self.window.scale_factor()) } else { None };
        let cursor_ground = self.camera.screen_to_ground(self.hands.selection.cursor(), &self.map.heights);
        let placement_spot = self.hands.placing.and_then(|blueprint| {
            placement_target(&self.map.placement_map(), blueprint, self.hands.selection.cursor(), cursor_ground, &self.camera, &self.map.heights, &snapshot.units, &pending, self.window.scale_factor())
        });
        let grid_lines = self.hands.placing.zip(placement_spot)
            .map(|(blueprint, cell)| {
                // As high as the structure would stand, so that its footprint falls on the lines.
                let site = self.placement_site(blueprint, cell, true);
                ui::placement_grid_lines(cell, self.map.blueprints.get(blueprint).footprint, f64::from(TERRAIN_CELL_UNITS), site.center[2], self.map.cells_per_side)
            })
            .unwrap_or_default();
        let placement_sites = self.placement_sites(&snapshot, &selected, placement_spot, cursor_ground);
        // While placing an extractor, mark the deposits it can go on.
        // A geothermal plant marks the free vents the same way.
        let extractor = self.hands.placing.filter(|blueprint| {
            let unit = self.map.blueprints.get(*blueprint);
            unit.requires_deposit || unit.requires_vent
        });
        let site_footprint = extractor.map_or(1, |blueprint| self.map.blueprints.get(blueprint).footprint);
        let open_sites: Vec<(u32, u32)> =
            extractor.map_or_else(Vec::new, |blueprint| free_deposits(&self.map.placement_map(), blueprint, &snapshot.units, &pending));
        let open_deposits: Vec<[f64; 3]> = open_sites.iter().map(|&cell| site_position(cell, site_footprint, &self.map.heights)).collect();
        let snapped_deposit = placement_spot.filter(|cell| open_sites.contains(cell)).map(|cell| site_position(cell, site_footprint, &self.map.heights));
        let group_rows = self.hands.control_groups.in_use(&snapshot.units);
        // A lesson holding the clock while a step is read is not a pause of the player's.
        let game_paused = !self.lesson_held && self.session.driver.as_ref().is_some_and(SimDriver::is_paused);
        if self.hands.selection.selected() != self.last_selected.as_slice() {
            ui::reset_build_tiers(&self.egui_context);
            self.last_selected = self.hands.selection.selected().to_vec();
        }
        let nuclear_missiles = ui::nuclear_missiles(&self.session.previous.projectiles, &snapshot.projectiles, alpha);
        let palette = self.session.colors.shown(self.ally_colors);
        Shown { snapshot, alpha, selected, trails, beams, beam_time, pending, handles, hovered_handle, placement_spot, placement_sites, grid_lines, open_deposits, snapped_deposit, group_rows, game_paused, nuclear_missiles, palette, pixels_per_point }
    }

    /// Every structure a click would place now. While dragging, that is the whole row;
    /// extractors stay where they snapped. What a template has standing already is left out.
    fn placement_sites(&self, snapshot: &SimSnapshot, selected: &[SimId], spot: Option<(u32, u32)>, cursor_ground: Option<[f64; 2]>) -> Vec<PlacementSite> {
        if let (Some(blueprint), Some(spot)) = (self.hands.placing, spot) {
            let unit = self.map.blueprints.get(blueprint);
            let cells = self.hands.row.map_or_else(|| vec![spot], |row| row.cells(unit, self.hands.selection.cursor(), spot));
            let queued = pending_builds(snapshot);
            return cells
                .into_iter()
                .map(|cell| self.placement_site(blueprint, cell, placement_is_valid(&self.map.placement_map(), blueprint, cell, &snapshot.units, &queued)))
                .collect();
        }
        let (Some(held), Some(ground)) = (&self.hands.template, cursor_ground) else {
            return Vec::new();
        };
        template_spots(snapshot, selected, &self.map, ground, &held.template)
            .into_iter()
            .filter(|spot| spot.fit != Fit::Standing)
            .map(|spot| self.placement_site(spot.blueprint, spot.cell, spot.fit == Fit::Open))
            .collect()
    }

    /// A structure with its lowest corner at `cell`, on the ground under its middle, or on the
    /// water for what floats.
    fn placement_site(&self, blueprint: BlueprintId, cell: (u32, u32), valid: bool) -> PlacementSite {
        let cell_units = f64::from(TERRAIN_CELL_UNITS);
        let unit = self.map.blueprints.get(blueprint);
        let width = f64::from(unit.footprint) * cell_units;
        let (x, y) = (f64::from(cell.0) * cell_units + width * 0.5, f64::from(cell.1) * cell_units + width * 0.5);
        let ground = self.map.heights.height_at(x, y);
        let floats = unit.on_water || unit.move_class() == MoveClass::Hover;
        let height = if floats { ground.max(f64::from(self.map.water_level)) } else { ground };
        PlacementSite { blueprint, center: [x, y, height], width, valid, hidden: unit.field_built }
    }

    /// Runs the interface, and hands back what to draw of it. What the player asks for goes in
    /// `asked`.
    pub fn run_interface(&mut self, shown: &Shown, asked: &mut Asked) -> UiFrame {
        // What a screen reader did to the mirrored menu, for egui.
        #[cfg(target_arch = "wasm32")]
        if let Some(mirror) = &mut self.menu_mirror {
            for request in mirror.take_requests() {
                self.egui_state.egui_input_mut().events.push(egui::Event::AccessKitActionRequest(request));
            }
        }
        let raw_input = self.egui_state.take_egui_input(&self.window);
        let egui_context = self.egui_context.clone();
        let output = egui_context.run_pass(raw_input, |ctx| self.interface(ctx, shown, asked));
        // A faint tick for each button pressed.
        if output.platform_output.events.iter().any(|event| matches!(event, egui::output::OutputEvent::Clicked(_))) {
            self.hearing.play(audio::OneShot::Click, self.preferences.settings.interface_gain());
        }
        #[cfg_attr(not(target_arch = "wasm32"), allow(unused_mut))]
        let mut platform_output = output.platform_output;
        #[cfg(target_arch = "wasm32")]
        if let (Some(mirror), Some(words)) = (&mut self.menu_mirror, self.hearing.announcer.take_unsaid()) {
            mirror.say(&words);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = self.hearing.announcer.take_unsaid();
        #[cfg(target_arch = "wasm32")]
        if let Some(mirror) = &mut self.menu_mirror {
            // The open menu, or else the match summary, if either shows.
            let menu = if self.game_menu.is_open() {
                Some((self.game_menu.title(), true, sim_engine::game_menu::GameMenu::window_id(), self.game_menu.backdrop()))
            } else {
                asked.summary_title.map(|title| (title, false, sim_engine::match_summary::window_id(), None))
            };
            match menu {
                Some((title, modal, id, after)) => {
                    // egui writes its tree from the frame after it is asked to.
                    self.egui_context.enable_accesskit();
                    let area = self.egui_context.memory(|memory| memory.area_rect(id));
                    if let (Some(update), Some(area)) = (platform_output.accesskit_update.take(), area) {
                        mirror.sync(Some((title, modal)), &sim_engine::menu_access::controls(&update, area, after));
                    }
                }
                None => mirror.sync(None, &[]),
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = asked.summary_title;
        self.egui_state.handle_platform_output(&self.window, platform_output);
        UiFrame {
            primitives: self.egui_context.tessellate(output.shapes, output.pixels_per_point),
            textures: output.textures_delta,
            screen: egui_wgpu::ScreenDescriptor {
                size_in_pixels: [self.camera.viewport()[0] as u32, self.camera.viewport()[1] as u32],
                pixels_per_point: output.pixels_per_point,
            },
        }
    }

    fn interface(&mut self, ctx: &egui::Context, shown: &Shown, asked: &mut Asked) {
        shown.palette.clone().store(ctx);
        if self.session.chat.as_ref().is_none_or(|chat| !chat.is_open()) {
            ui::release_keyboard_focus(ctx);
        }
        // While the match opens, only its titles: the interface comes after.
        if let Some(time) = self.opening.time() {
            ui::planetfall_overlay(ctx, time, planetfall::CAMERA_SECONDS, &self.plan.map_name);
            return;
        }
        self.map_marks(ctx, shown);
        self.pointer(ctx, shown);
        if self.plan.watching {
            self.watching_panels(ctx, shown, asked);
        } else if self.plan.is_match {
            self.playing_panels(ctx, shown, asked);
        }
        let menu_options = MenuOptions {
            can_save_replay: self.plan.is_match && !self.plan.watching && (self.session.vault.is_some() || !self.plan.going_on),
            can_save_match: self.can_save_now(),
            has_saves: self.session.online.is_none() && self.session.spectating.is_none(),
            watch_link: self.session.watch_link.clone(),
            watchers: self.session.online.as_ref().and_then(|status| status.lock().ok().map(|status| status.watchers)).unwrap_or(0),
            leaving: self.saver.as_ref().is_some_and(super::saves::Saver::is_leaving),
            can_restart: self.plan.is_match && !self.plan.watching && self.tutorial.is_none() && self.campaign.is_none() && self.session.online.is_none(),
            confirm_leave: self.plan.is_match && !self.plan.watching && shown.snapshot.match_result.is_none(),
            bloom_supported: self.renderer.bloom_supported(),
            has_sound: self.hearing.sound.is_some(),
            in_browser: cfg!(target_arch = "wasm32"),
            has_vault: cfg!(not(target_arch = "wasm32")),
        };
        asked.menu = self.game_menu.show(ctx, &mut self.preferences.settings, &menu_options);
        // The desktop's live region; the browser's is in the page.
        #[cfg(not(target_arch = "wasm32"))]
        self.hearing.announcer.show(ctx);
    }

    /// The marks on the map itself: orders, ranges, deposits, missiles and what is being placed.
    fn map_marks(&mut self, ctx: &egui::Context, shown: &Shown) {
        ui::draw_map_frame(ctx, &self.camera, &self.map.heights, shown.pixels_per_point);
        ui::draw_deposit_markers(ctx, &self.camera, &self.map.heights, &self.map.deposits, &self.map.vents, shown.pixels_per_point);
        if self.range_toggles.reclaim {
            ui::draw_reclaim_values(ctx, &self.camera, &shown.snapshot.wrecks, shown.pixels_per_point);
        }
        ui::draw_landmarks(ctx, &self.camera, &self.map.heights, &self.map.landmarks, shown.pixels_per_point);
        ui::placement_grid(ctx, &self.camera, &shown.grid_lines, f64::from(TERRAIN_CELL_UNITS), shown.pixels_per_point);
        ui::deposit_highlights(ctx, &self.camera, &shown.open_deposits, shown.snapped_deposit, shown.pixels_per_point);
        ui::pending_build_outlines(ctx, &self.camera, &shown.pending, shown.pixels_per_point);
        ui::placement_footprints(ctx, &self.camera, &shown.placement_sites, f64::from(TERRAIN_CELL_UNITS), shown.pixels_per_point);
        ui::distant_selection_markers(ctx, &self.camera, &shown.snapshot, &shown.selected, shown.pixels_per_point);
        // Those of ticks that no frame drew, too.
        for (_, skipped) in self.session.steps().rev().skip(1).take(FELT_TICKS) {
            ui::draw_interceptions(ctx, &self.camera, &skipped.interceptions, shown.pixels_per_point);
        }
        ui::draw_interceptions(ctx, &self.camera, &shown.snapshot.interceptions, shown.pixels_per_point);
        ui::draw_decoys(ctx, &self.camera, &shown.snapshot.decoys, shown.pixels_per_point);
        ui::draw_teleports(ctx, &self.camera, &self.map.heights, &shown.snapshot.teleports, shown.pixels_per_point);
        ui::draw_exotic(ctx, &self.camera, &self.map.heights, &shown.snapshot, shown.pixels_per_point);
        // The kinds of range toggled on, for all the viewer's units.
        let overlay_team = if self.plan.watching { self.watcher.view } else { self.driver_options.viewer };
        if self.overlay_cache.0 != (shown.snapshot.tick, self.range_toggles, overlay_team) {
            self.overlay_cache = ((shown.snapshot.tick, self.range_toggles, overlay_team), ui::outline_ranges(&ui::overlay_ranges(&shown.snapshot, overlay_team, &self.range_toggles, &self.map.blueprints), &self.map.heights));
        }
        ui::draw_range_outlines(ctx, &self.camera, &self.map.heights, &self.overlay_cache.1, ui::RingStyle::Faint, shown.pixels_per_point);
        // What the structure being placed will reach, around where it would go.
        if let (Some(blueprint), Some(cell)) = (self.hands.placing, shown.placement_spot) {
            let unit = self.map.blueprints.get(blueprint);
            let ranges = ui::placement_ranges(unit);
            if !ranges.is_empty() {
                let center = site_position(cell, unit.footprint, &self.map.heights);
                ui::draw_placement_ranges(ctx, &self.camera, &self.map.heights, [center[0], center[1]], &ranges, shown.pixels_per_point);
            }
        }
        // What the selection reaches, while nothing is being placed.
        if self.hands.placing.is_none() {
            let key = ui::SelectionReach::key(&shown.snapshot, &shown.selected);
            if self.reach_cache.0 != key {
                self.reach_cache = (key, ui::SelectionReach::of(&shown.snapshot, &shown.selected, &self.map.blueprints, &self.map.heights, self.map.reach.terrain(), self.map.water()));
            }
            self.reach_cache.1.draw(ctx, &self.camera, &self.map.heights, shown.pixels_per_point);
        }
        ui::draw_blips(ctx, &self.camera, &shown.snapshot.blips, shown.pixels_per_point);
        ui::draw_nuclear_missiles(ctx, &self.camera, &shown.nuclear_missiles, shown.pixels_per_point);
        ui::order_trails(ctx, &self.camera, &shown.trails, shown.pixels_per_point);
        match &self.hands.order_drag {
            Some((handle, _)) => {
                ui::draw_dragged_order(ctx, &self.camera, handle, self.hands.selection.cursor(), shown.pixels_per_point);
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
            }
            None => ui::draw_order_handles(ctx, &self.camera, &shown.handles, shown.hovered_handle, self.orders_view_strength, shown.pixels_per_point),
        }
        if shown.hovered_handle.is_some() {
            ctx.set_cursor_icon(egui::CursorIcon::Grab);
        }
        ui::order_feedback(ctx, &self.camera, &shown.snapshot, &self.hands.feedback, shown.pixels_per_point);
        if let Some(held) = self.hands.held_move.as_ref().filter(|held| held.previewing(&self.camera, &self.map, self.hands.selection.cursor(), self.hands.now())) {
            let facing = held.facing(&self.camera, &self.map, self.hands.selection.cursor());
            let spots = sim_engine::input::orders::move_preview(&held.orders, facing, &shown.snapshot.units, &self.map.blueprints, self.map.has_water);
            ui::draw_move_preview(ctx, &self.camera, &self.map.heights, held.ground, facing, &spots, shown.pixels_per_point);
        }
    }

    /// The pointer, and the hint beside it: what a click does where it is.
    fn pointer(&self, ctx: &egui::Context, shown: &Shown) {
        if let Some(order) = self.hands.armed {
            ui::armed_order_hint(ctx, order);
        }
        if (self.hands.armed.is_some() || self.hands.placing.is_some() || self.hands.template.is_some()) && self.hands.order_drag.is_none() {
            ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        if let Some(order @ (ArmedOrder::Repair | ArmedOrder::Reclaim)) = self.hands.armed.filter(|_| self.hands.order_drag.is_none() && !ctx.is_pointer_over_egui()) {
            ui::draw_armed_pointer(ctx, order);
        }
        // A red target for the pointer, wherever a click fires: armed to launch or
        // attack the ground, or a right-click that attacks or launches, below.
        let mut target_pointer = matches!(self.hands.armed, Some(ArmedOrder::Launch | ArmedOrder::AttackGround)) && self.hands.order_drag.is_none() && !ctx.is_pointer_over_egui();
        // Over an enemy, in sight or on radar, the pointer says what a right-click
        // does: an attack or a launch, if it gives one, or not allowed, if nothing
        // selected can reach it or hit it.
        if self.hands.armed.is_none() && self.hands.placing.is_none() && self.hands.template.is_none() && self.hands.order_drag.is_none() && shown.hovered_handle.is_none() && !shown.selected.is_empty() && !self.plan.watching && !ctx.is_pointer_over_egui() {
            let click = RightClick {
                selected: &shown.selected,
                units: &shown.snapshot.units,
                wrecks: &shown.snapshot.wrecks,
                blueprints: &self.map.blueprints,
                team: player_team(),
                camera: &self.camera,
                cursor: self.hands.selection.cursor(),
                ground: None,
                attack_move: false,
                contacts: &shown.snapshot.contacts,
                surfaced: &shown.snapshot.surfaced,
                water: self.map.water(),
                reach: Some(&self.map.reach),
            };
            use sim_engine::input::orders::{Pointer, PointerTarget};
            match sim_engine::input::orders::right_click_pointer(&click) {
                Some(Pointer::Enemy(PointerTarget::Attack | PointerTarget::Launch)) => target_pointer = true,
                Some(Pointer::Enemy(PointerTarget::OutOfReach | PointerTarget::GroundInTheWay)) => ctx.set_cursor_icon(egui::CursorIcon::NotAllowed),
                // Over a friend, a wreck or an enemy to capture, the glyph of
                // what a right-click there does.
                Some(pointer) => {
                    if let Some(glyph) = ui::pointer_glyph(pointer) {
                        ui::draw_glyph_pointer(ctx, glyph);
                    }
                }
                None => {}
            }
        }
        if target_pointer {
            ctx.set_cursor_icon(egui::CursorIcon::None);
            ui::draw_target_pointer(ctx);
        }
    }

    /// The panels of someone who only watches.
    fn watching_panels(&mut self, ctx: &egui::Context, shown: &Shown, asked: &mut Asked) {
        ui::world_overlay(ctx, &self.camera, &shown.snapshot, &shown.selected, &self.map.blueprints, shown.pixels_per_point);
        let speed = self.session.driver.as_ref().map_or(1, SimDriver::speed);
        let state = ui::WatchState { map: &self.plan.map_name, seed: self.plan.seed, view: self.watcher.view, speed, paused: shown.game_paused, replay: self.plan.replay.is_some(), focus: self.watcher.focus.and_then(|index| Some((index, self.watcher.names.get(index)?.as_str()))), names: &self.watcher.names, online: self.session.watch_status() };
        ui::watch_bar(ctx, &shown.snapshot, &self.map.blueprints, &state, &mut self.range_toggles, &mut asked.actions);
        let observer_state = sim_engine::observer::ObserverState { names: &self.watcher.names, focus: self.watcher.focus, measure: self.watcher.measure };
        sim_engine::observer::panel(ctx, &shown.snapshot, &self.watcher.history, &observer_state, &mut self.watcher.measure, &mut asked.actions);
        if let Some(replay) = self.plan.replay {
            let seeking = self.session.driver.as_ref().is_some_and(SimDriver::seeking);
            let timeline = ui::TimelineState { tick: shown.snapshot.tick, end: replay.end.tick, seeking, parted: shown.snapshot.replay_parted };
            ui::replay_timeline(ctx, &timeline, &mut self.watcher.scrub, &mut asked.actions);
        }
        self.minimap.show(ctx, &self.camera, &self.map.heights, f64::from(self.map.water_level), &self.climate, &shown.snapshot, self.map.fog_side, &mut asked.actions);
        if let Some(status) = self.session.spectating.as_ref().and_then(|status| status.lock().ok().map(|status| status.clone())) {
            online_banner(ctx, &status, sim_engine::net::watch::WATCHER_SLOT);
            let stopped = status.ended.as_deref().filter(|_| status.backlog == 0 && status.watch.is_some_and(|watch| watch.live.over));
            return ui::watched_match_end_window(ctx, shown.snapshot.match_result, stopped, shown.snapshot.tick, self.plan.map_source.per_team(), &self.watcher.names, &mut asked.actions);
        }
        let stopped = shown.snapshot.tick >= self.plan.replay.map_or_else(|| sim_engine::soak::match_tick_limit(self.plan.map_source.per_team(), self.plan.map_source.map_units()), |replay| replay.end.tick);
        ui::watch_end_window(ctx, shown.snapshot.match_result, stopped, shown.snapshot.tick, self.plan.seed, self.plan.replay.is_some(), &mut asked.actions);
    }

    /// The panels of someone who plays.
    fn playing_panels(&mut self, ctx: &egui::Context, shown: &Shown, asked: &mut Asked) {
        ui::world_overlay(ctx, &self.camera, &shown.snapshot, &shown.selected, &self.map.blueprints, shown.pixels_per_point);
        let sound_label = self.hearing.sound.as_ref().map(|_| self.preferences.settings.sound_label());
        let names = match (&self.session.chat, self.session.online.as_ref().and_then(|status| status.lock().ok())) {
            (Some(chat), Some(status)) => chat.names(&status),
            _ => Vec::new(),
        };
        ui::resource_bar(ctx, &shown.snapshot, &self.map.blueprints, &self.plan.map_name, sound_label.as_deref(), shown.game_paused, self.session.driver.as_ref().map_or(1, SimDriver::speed), player_team(), self.session.online_end.as_ref().map(|end| sim_engine::sim::components::PlayerId(end.slot)), &names, &mut self.range_toggles, &mut asked.actions);
        self.minimap.show(ctx, &self.camera, &self.map.heights, f64::from(self.map.water_level), &self.climate, &shown.snapshot, self.map.fog_side, &mut asked.actions);
        ui::commander_alert(ctx, self.hearing.attack_alarm.alert_strength());
        ui::alert_feed(ctx, &self.hearing.alerts, &mut asked.actions);
        sim_engine::minimap::draw_pings(ctx, &self.map.heights, self.hearing.alerts.pings().map(|(at, progress, urgent)| sim_engine::minimap::Ping { at, progress, color: sim_engine::minimap::alert_ping_color(urgent), steady: false }));
        if let Some(chat) = self.session.chat.as_mut() {
            let status = self.session.online.as_ref().and_then(|status| status.lock().ok().map(|status| status.clone())).unwrap_or_default();
            chat.draw_marks(ctx, &self.camera, &self.map.heights, shown.pixels_per_point);
            chat.show(ctx, &status, &mut asked.actions);
        }
        if let Some((blue, red, tier)) = self.plan.scenario_start {
            ui::scenario_score(ctx, &shown.snapshot, &self.map.blueprints, [blue, red], tier, self.plan.fog);
        }
        if self.tutorial.is_some() || self.guide.is_some() {
            let seen = Seen { snapshot: &shown.snapshot, selected: &shown.selected, db: &self.map.blueprints, focus: self.camera.focus(), altitude: self.camera.altitude() };
            let view = View { seen: &seen, camera: &self.camera, heights: &self.map.heights, pixels_per_point: shown.pixels_per_point };
            if let Some(tutorial) = self.tutorial.as_mut() {
                tutorial.show(ctx, &view, &mut asked.lessons);
            }
            if let Some(guide) = self.guide.as_mut() {
                asked.lessons.extend(guide.show(ctx, &view).map(TutorialAction::Look));
            }
        }
        if let Some(campaign) = self.campaign.as_mut() {
            // Without the briefing, as when a test runs the level.
            // A test run from the start shows the briefing, for a picture of it.
            if self.plan.options.autotest_seconds.is_some() && self.plan.options.fast_forward > 0 && campaign.briefing() {
                asked.campaign.push(sim_engine::campaign_panel::CampaignAction::Begin);
                campaign.skip_briefing();
            }
            campaign.show(ctx, &self.camera, &self.map.heights, shown.snapshot.campaign.as_deref(), shown.snapshot.tick, shown.pixels_per_point, cfg!(target_arch = "wasm32"), &mut asked.campaign);
        }
        ui::control_group_bar(ctx, &shown.group_rows, &shown.snapshot, player_team(), &self.map.blueprints, &shown.selected, &mut asked.actions);
        ui::quick_select_bar(ctx, &shown.snapshot, player_team(), &self.map.blueprints, &shown.selected, self.camera.focus(), &mut self.quick_select, &mut asked.actions);
        ui::command_panel(ctx, &shown.snapshot, &shown.selected, &self.map.blueprints, self.hands.armed, (&self.preferences.settings.templates, self.hands.template.as_ref().map(|held| held.index)), &mut asked.actions);
        if self.hands.template.is_some() {
            ui::template_hint(ctx);
        }
        if let Some(blueprint) = self.hands.placing.filter(|_| self.hands.order_drag.is_none()) {
            ui::placement_hint(ctx, &self.map.blueprints, blueprint);
        }
        // The tutorial's panel offers its own retry.
        if let Some(result) = shown.snapshot.match_result.filter(|_| self.tutorial.is_none() && self.campaign.is_none()) {
            let online_status = self.session.online.as_ref().and_then(|status| status.lock().ok().map(|status| status.clone()));
            match (online_status, &self.session.online_end) {
                (Some(status), Some(end)) => online_match_end_window(ctx, result, player_team(), &status, end, &mut asked.actions),
                _ => {
                    let summary = sim_engine::match_summary::Summary {
                        result,
                        player: player_team(),
                        snapshot: &shown.snapshot,
                        history: &self.watcher.history,
                        names: &self.watcher.names,
                        map: &self.plan.map_name,
                        can_restart: self.session.online.is_none(),
                        easy_is_next: self.plan.easy_is_next(),
                        world: self.session.tally.as_ref().filter(|_| self.preferences.settings.world_tally).and_then(|tally| tally.line.lock().ok().map(|line| line.clone())),
                    };
                    if let Some(link) = self.summary_state.share.poll() {
                        sim_engine::match_summary::copy_link(ctx, &link);
                    }
                    asked.summary_title = sim_engine::match_summary::window(ctx, &summary, &mut self.summary_state, &mut asked.actions);
                }
            }
        }
        if let Some(status) = self.session.online.as_ref().and_then(|status| status.lock().ok().map(|status| status.clone())) {
            online_banner(ctx, &status, self.session.online_end.as_ref().map_or(0, |end| end.slot));
        }
    }
}
