//! The player's hands on the match: what the mouse and the keys pick, arm, place and drag. The
//! orders themselves are given in `orders`. Nothing here draws or needs a window, so that tests
//! can press keys.

use std::time::Duration;

use sim_engine::input::feedback::{MarkerKind, OrderFeedback};
use sim_engine::input::hotkeys;
use sim_engine::input::orders::{
    assist_orders, attack_ground_orders, capture_orders, discharge_orders, launch_orders, line_cells, mobile_units, move_orders, pending_builds, placement_cell,
    placement_target, repair_orders, right_click_orders,
};
use sim_engine::input::selection::{ControlGroups, Selection, group_center};
use sim_engine::math::fp::{Fp, Vec2Fp};
use sim_engine::render::camera::Camera;
use sim_engine::sim::blueprints::BlueprintId;
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::{BuildTask, SimId, Team};
use sim_engine::driver::SimDriver;
use sim_engine::ui::{self, ArmedOrder, DraggableOrder, OrderHandle, UiAction};
use web_time::Instant;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use super::map_info::{MapInfo, raw_to_world};
use super::orders::{
    ClickPlan, HeldMove, commander_of, drop_order, ground_point, issue_planned_orders, patrol_to_cursor, place_structures, right_click_refusal, spare_enhancing, start_load,
};
use super::session::{Session, player_team, toggle_pause};

/// How far the camera orbits for each pixel the mouse moves with Space held: across a wide
/// screen is most of a turn.
const ORBIT_RADIANS_PER_PIXEL: f64 = 0.004;
const ORBIT_DEGREES_PER_PIXEL: f64 = 0.08;
/// A press of Space shorter than this, with no orbit, is a tap.
const SPACE_TAP: Duration = Duration::from_millis(300);
/// A Shift-press on an order's icon that moves less than this is only a click.
const MIN_ORDER_DRAG_PIXELS: f64 = 6.0;

/// The match as the hands reach it.
pub struct Field<'a> {
    pub session: &'a Session,
    pub camera: &'a mut Camera,
    pub map: &'a MapInfo,
    /// Pixels to a point on the screen.
    pub scale: f64,
    /// Not the stress test's battle, which has no player.
    pub is_match: bool,
    pub watching: bool,
    /// Whose sight a watcher sees by, and whether it is a replay they watch.
    pub watch_view: Option<Team>,
    pub is_replay: bool,
}

/// A key going down or up, by the letter the player gave its work to.
#[derive(Copy, Clone)]
pub struct Key {
    pub code: KeyCode,
    pub pressed: bool,
    pub repeat: bool,
}

pub struct Hands {
    pub selection: Selection,
    pub placing: Option<BlueprintId>,
    pub armed: Option<ArmedOrder>,
    /// Where a Shift-drag row of structures began, while the button is held.
    pub line_start: Option<(u32, u32)>,
    pub feedback: OrderFeedback,
    pub clock: Instant,
    /// One entry for each patrol point right-clicked while P is held: once there is one, the
    /// patrol is under way, and the rest join its loop.
    pub patrol_points: Vec<Vec2Fp>,
    /// Whether P is held down.
    pub patrol_held: bool,
    pause_chord: bool,
    /// The arrow keys held: up, down, left and right.
    pub held_keys: [bool; 4],
    /// Space held: when it went down, whether the mouse has turned the camera since, and where
    /// the cursor last was.
    pub orbit_key: Option<(Instant, bool, [f64; 2])>,
    pub alt_held: bool,
    pub shift_held: bool,
    pub command_held: bool,
    /// What the keys asked for, carried out with the interface's own at the next frame.
    pub actions: Vec<UiAction>,
    pub control_groups: ControlGroups,
    /// An order being dragged, and where the drag started.
    pub order_drag: Option<(OrderHandle, [f64; 2])>,
    /// A move whose button is still down, previewed and turned by dragging (`HeldMove`).
    pub held_move: Option<HeldMove>,
    pub cursor_inside: bool,
}

impl Hands {
    pub fn new(map: &MapInfo) -> Self {
        let mut selection = Selection::default();
        selection.set_armed(sim_engine::input::selection::army_table(&map.blueprints));
        selection.set_commanders(sim_engine::input::selection::commander_table(&map.blueprints));
        Self {
            selection,
            placing: None,
            armed: None,
            line_start: None,
            feedback: OrderFeedback::default(),
            clock: Instant::now(),
            patrol_points: Vec::new(),
            patrol_held: false,
            pause_chord: false,
            held_keys: [false; 4],
            orbit_key: None,
            alt_held: false,
            shift_held: false,
            command_held: false,
            actions: Vec::new(),
            control_groups: ControlGroups::default(),
            order_drag: None,
            held_move: None,
            cursor_inside: true,
        }
    }

    /// Seconds since the window opened.
    pub fn now(&self) -> f64 {
        self.clock.elapsed().as_secs_f64()
    }

    /// Lets go of whatever is armed or being placed.
    pub fn let_go(&mut self) {
        self.armed = None;
        self.placing = None;
        self.line_start = None;
        self.patrol_points.clear();
    }

    /// Arms an order for the next click.
    pub fn arm(&mut self, order: ArmedOrder) {
        self.let_go();
        self.armed = Some(order);
    }

    /// Takes a structure up, to place with the next click.
    pub fn begin_placing(&mut self, blueprint: BlueprintId) {
        self.let_go();
        self.placing = Some(blueprint);
    }

    /// Lets go of every key held, Space and the view it turns too: they come up where it is not
    /// seen, as in the menu or while typing.
    pub fn release_keys(&mut self, camera: &mut Camera) {
        self.held_keys = [false; 4];
        self.patrol_held = false;
        if self.orbit_key.take().is_some() {
            camera.end_orbit();
        }
    }

    /// The window lost the keyboard and the mouse: a key let go elsewhere is let go here. Without
    /// it an arrow key held on leaving moved the view on until it was pressed again.
    pub fn lose_focus(&mut self, camera: &mut Camera) {
        self.held_move = None;
        self.release_keys(camera);
    }

    pub fn move_cursor(&mut self, to: [f64; 2], camera: &mut Camera) {
        // With Space held, the mouse turns the camera round the middle of the view.
        if let Some((_, moved, last)) = &mut self.orbit_key {
            let (dx, dy) = (to[0] - last[0], to[1] - last[1]);
            if dx != 0.0 || dy != 0.0 {
                camera.orbit(dx * ORBIT_RADIANS_PER_PIXEL, -dy * ORBIT_DEGREES_PER_PIXEL);
                *moved = true;
            }
            *last = to;
        }
        self.selection.move_cursor(to);
    }

    /// A mouse button come up.
    pub fn release(&mut self, field: &mut Field<'_>, button: MouseButton) {
        // A held move goes when its button comes up, facing the way it was dragged.
        if let Some(held) = self.held_move.take_if(|held| held.button == button) {
            let now = self.now();
            held.release(field.session, &self.selection, field.camera, field.map, &mut self.feedback, now);
            if button == MouseButton::Left {
                self.finish_selecting(field);
            }
            return;
        }
        if button != MouseButton::Left {
            return;
        }
        if let Some((handle, start)) = self.order_drag.take() {
            self.placing = None;
            let cursor = self.selection.cursor();
            if (cursor[0] - start[0]).hypot(cursor[1] - start[1]) < MIN_ORDER_DRAG_PIXELS {
                // Barely moved, so this was a Shift-click on whatever is there.
                self.selection.begin_drag();
                self.finish_selecting(field);
            } else {
                drop_order(field.session, &self.selection, field.camera, field.map, &mut self.feedback, &handle, field.scale);
            }
            return;
        }
        if let (Some(start), Some(blueprint)) = (self.line_start.take(), self.placing) {
            let unit = field.map.blueprints.get(blueprint);
            let footprint = unit.footprint;
            let end = field.camera.screen_to_ground(self.selection.cursor(), &field.map.heights).map_or(start, |ground| placement_cell(ground, footprint));
            // Deposits are never in a row, so an extractor stays where it snapped.
            let cells = if unit.requires_deposit || unit.requires_vent { vec![start] } else { line_cells(start, end, footprint) };
            let placed = place_structures(field.session, &self.selection, field.map, &mut self.feedback, blueprint, &cells, true);
            if placed && !self.shift_held {
                self.placing = None;
            }
        }
        self.finish_selecting(field);
    }

    /// Selects what is under the cursor or in the box drawn.
    fn finish_selecting(&mut self, field: &Field<'_>) {
        self.selection.set_clock(self.now());
        self.selection.finish_drag(&field.session.current.units, field.camera, player_team(), self.shift_held);
    }

    /// The left button gone down: gives what is armed, places what is being placed, or starts
    /// selecting.
    pub fn press_left(&mut self, field: &mut Field<'_>) {
        if let Some(order) = self.armed {
            self.give_armed(field, order);
        } else if let Some(blueprint) = self.placing {
            let ground = field.camera.screen_to_ground(self.selection.cursor(), &field.map.heights);
            let pending = pending_builds(&field.session.current);
            let target = placement_target(
                &field.map.placement_map(),
                blueprint,
                self.selection.cursor(),
                ground,
                field.camera,
                &field.map.heights,
                &field.session.current.units,
                &pending,
                field.scale,
            );
            if let Some(cell) = target {
                if self.shift_held {
                    // Placed on release, as one building or a row if the mouse moved.
                    self.line_start = Some(cell);
                } else if place_structures(field.session, &self.selection, field.map, &mut self.feedback, blueprint, &[cell], false) {
                    self.placing = None;
                }
            }
        } else {
            // With Shift held, an order's icon can be picked up.
            let handles = if field.is_match && self.shift_held { ui::order_handles(&field.session.current) } else { Vec::new() };
            match ui::handle_under_cursor(&handles, field.camera, self.selection.cursor(), field.scale) {
                Some(index) => {
                    let handle = handles[index].clone();
                    if let DraggableOrder::Build { task: BuildTask::Build { blueprint, .. }, .. } = handle.order {
                        // Shows the same preview, grid, and deposits as placing a new one.
                        self.placing = Some(blueprint);
                    }
                    self.order_drag = Some((handle, self.selection.cursor()));
                }
                None => self.selection.begin_drag(),
            }
        }
    }

    /// The right button gone down: cancels what is under way, or orders what is selected.
    pub fn press_right(&mut self, field: &mut Field<'_>) {
        self.line_start = None;
        if self.held_move.as_ref().is_some_and(|held| held.button == MouseButton::Left) {
            // Right-click lets a held move go without giving it.
            self.held_move = None;
        } else if self.order_drag.take().is_some() {
            // Right-click cancels the drag, and the order stays where it was.
            self.placing = None;
        } else if self.armed.take().is_some() || self.placing.take().is_some() {
            // Right-click only cancels what was armed.
            self.patrol_points.clear();
        } else if self.patrol_held {
            // Each right-click while P is held is a patrol point: the first starts the
            // patrol, and the rest join its loop.
            let queued = self.shift_held || !self.patrol_points.is_empty();
            if patrol_to_cursor(field.session, &self.selection, field.camera, field.map, &mut self.feedback, queued) {
                self.patrol_points.push(Vec2Fp::ZERO);
            }
        } else if self.selection.selected().is_empty() {
            // With nothing selected there is nothing to order, so the camera
            // jumps to put the spot clicked in the middle of the view, at the
            // same zoom.
            if let Some([x, y]) = field.camera.screen_to_ground(self.selection.cursor(), &field.map.heights) {
                field.camera.look_at(x, y, 0.0);
            }
        } else {
            // Ctrl (or Cmd) makes a move a formation move. A move goes when
            // the button comes up, so that holding it shows where the units
            // end up and a drag turns them; anything else goes now.
            let reason = if self.alt_held { "The selected units cannot do that" } else { right_click_refusal(field.session, &self.selection, field.camera, field.map) };
            self.hold_move(field, MouseButton::Right, (self.alt_held, self.shift_held, self.command_held), reason, right_click_orders);
        }
    }

    /// Plans a click's orders, and holds them if they are moves, until `button` comes up.
    fn hold_move(&mut self, field: &Field<'_>, button: MouseButton, (attack_move, queued, formation): (bool, bool, bool), reason: &'static str, plan: ClickPlan) {
        let now = self.now();
        self.held_move = HeldMove::press(field.session, &self.selection, field.camera, field.map, &mut self.feedback, button, now, (attack_move, queued, formation), reason, plan).0;
    }

    /// Gives what a click at the cursor orders, and says whether that was anything.
    fn click_order(&mut self, field: &Field<'_>, queued: bool, reason: &str, plan: ClickPlan) -> bool {
        issue_planned_orders(field.session, &self.selection, field.camera, field.map, &mut self.feedback, false, queued, false, reason, plan)
    }

    /// A click with an order armed. With Shift it stays armed for another, and after a miss, so
    /// that the player can try again.
    fn give_armed(&mut self, field: &Field<'_>, order: ArmedOrder) {
        match order {
            // With Shift, each click queues another, and the order stays armed.
            // Each goes when the button comes up, so that holding it
            // shows where the units end up and a drag turns them.
            ArmedOrder::Move => {
                if !self.shift_held {
                    self.armed = None;
                }
                self.hold_move(field, MouseButton::Left, (false, self.shift_held, false), "The selected units cannot move", move_orders);
            }
            ArmedOrder::AttackMove => {
                if !self.shift_held {
                    self.armed = None;
                }
                self.hold_move(field, MouseButton::Left, (true, self.shift_held, false), "The selected units cannot do that", right_click_orders);
            }
            ArmedOrder::Formation => {
                if !self.shift_held {
                    self.armed = None;
                }
                let plan = if self.alt_held { right_click_orders } else { move_orders };
                self.hold_move(field, MouseButton::Left, (self.alt_held, self.shift_held, true), "The selected units cannot move", plan);
            }
            ArmedOrder::AttackGround => {
                if self.click_order(field, false, "Nothing selected can fire at that", attack_ground_orders) && !self.shift_held {
                    self.armed = None;
                }
            }
            // A click patrols there at once; with Shift, after what the units are doing,
            // and each further Shift-click joins the loop, with patrol still armed.
            ArmedOrder::Patrol => {
                if patrol_to_cursor(field.session, &self.selection, field.camera, field.map, &mut self.feedback, self.shift_held) && !self.shift_held {
                    self.armed = None;
                }
            }
            ArmedOrder::Discharge => {
                if self.click_order(field, false, "Click an enemy to Discharge", discharge_orders) {
                    if !self.shift_held {
                        self.armed = None;
                    }
                    // It waits for the energy, so say so.
                    let needed = field.map.blueprints.iter().find_map(|unit| unit.discharge).map_or(0, |discharge| discharge.energy_required.to_num::<i64>());
                    if field.session.current.economy.energy < needed {
                        self.feedback.show_rejected(None, &format!("Discharge is waiting for {needed} energy in store"));
                    }
                }
            }
            // With Shift, it stays armed for another launch.
            ArmedOrder::Launch => {
                if self.click_order(field, false, "Click an enemy or the ground within the launchers' reach", launch_orders) && !self.shift_held {
                    self.armed = None;
                }
            }
            ArmedOrder::Capture => {
                if self.click_order(field, self.shift_held, "Click an enemy unit or structure to capture", capture_orders) && !self.shift_held {
                    self.armed = None;
                }
            }
            ArmedOrder::Repair => {
                if self.click_order(field, self.shift_held, "Click a friendly unit that is being built, damaged, or building something", repair_orders) && !self.shift_held {
                    self.armed = None;
                }
            }
            ArmedOrder::Load => {
                if self.click_order(field, self.shift_held, "Click a transport for the selected land units to board, or a land unit for the selected transport to pick up", sim_engine::input::orders::load_orders) && !self.shift_held {
                    self.armed = None;
                }
            }
            ArmedOrder::Unload => {
                let transports = ui::loaded_transports(&field.session.current, self.selection.selected());
                let ground = field.camera.screen_to_ground(self.selection.cursor(), &field.map.heights);
                match ground {
                    _ if transports.is_empty() => self.feedback.show_rejected(None, "Nothing on board: load the transport first (Ctrl+L)"),
                    Some(point) => {
                        self.armed = None;
                        let order = SimCommand::Unload { transports, point: Vec2Fp::new(Fp::from_num(point[0]), Fp::from_num(point[1])) };
                        self.feedback.show_orders(std::slice::from_ref(&order), ground_point(ground, &field.map.heights), &field.map.blueprints, "");
                        field.session.send(order);
                    }
                    None => self.feedback.show_rejected(None, "Click the ground to unload"),
                }
            }
            // With Shift, it queues and stays armed for another.
            ArmedOrder::Spread => {
                let units = mobile_units(self.selection.selected(), &field.session.current.units, &field.map.blueprints);
                let ground = field.camera.screen_to_ground(self.selection.cursor(), &field.map.heights);
                match ground {
                    _ if units.is_empty() => self.feedback.show_rejected(None, "No units selected that can move"),
                    Some(point) => {
                        if !self.shift_held {
                            self.armed = None;
                        }
                        let order = SimCommand::SpreadAttack { units, goal: Vec2Fp::new(Fp::from_num(point[0]), Fp::from_num(point[1])), queued: self.shift_held };
                        let (orders, held) = spare_enhancing(field.session, vec![order]);
                        let reason = if held { sim_engine::input::orders::ENHANCING_HELD } else { "" };
                        self.feedback.show_orders(&orders, ground_point(ground, &field.map.heights), &field.map.blueprints, reason);
                        for order in orders {
                            field.session.send(order);
                        }
                    }
                    None => self.feedback.show_rejected(None, "Click the ground to attack"),
                }
            }
            ArmedOrder::Teleport => {
                let units = ui::teleporters(&field.session.current, self.selection.selected(), &field.map.blueprints);
                let ground = field.camera.screen_to_ground(self.selection.cursor(), &field.map.heights);
                match ground {
                    _ if units.is_empty() => self.feedback.show_rejected(None, "No units selected that can teleport"),
                    Some(point) if ui::senses_spot(&field.session.current, point) => {
                        self.armed = None;
                        let order = SimCommand::Teleport { units, point: Vec2Fp::new(Fp::from_num(point[0]), Fp::from_num(point[1])) };
                        let (orders, held) = spare_enhancing(field.session, vec![order]);
                        let reason = if held { sim_engine::input::orders::ENHANCING_HELD } else { "" };
                        self.feedback.show_orders(&orders, ground_point(ground, &field.map.heights), &field.map.blueprints, reason);
                        for order in orders {
                            field.session.send(order);
                        }
                    }
                    // Stays armed, so that the player can try again.
                    _ => self.feedback.show_rejected(None, "Can't teleport there: out of sight and radar"),
                }
            }
            ArmedOrder::Assist => {
                // Stays armed after a miss, so that the player can try again.
                if self.click_order(field, self.shift_held, "Click a friendly unit to assist", assist_orders) && !self.shift_held {
                    self.armed = None;
                }
            }
        }
    }

    /// A key that selects, arms or moves the view. Returns false for a key with no work here,
    /// which the rest of the interface may have a use for.
    pub fn key(&mut self, field: &mut Field<'_>, key: Key) -> bool {
        match key.code {
            KeyCode::ArrowUp => self.held_keys[0] = key.pressed,
            KeyCode::ArrowDown => self.held_keys[1] = key.pressed,
            KeyCode::ArrowLeft => self.held_keys[2] = key.pressed,
            KeyCode::ArrowRight => self.held_keys[3] = key.pressed,
            // Held, the mouse orbits the camera round the middle of the view, and
            // letting go puts it back as it usually looks. A quick tap that does not
            // move the mouse jumps to the commander, or pauses a watched match.
            KeyCode::Space => {
                if key.pressed {
                    if self.orbit_key.is_none() {
                        self.orbit_key = Some((Instant::now(), false, self.selection.cursor()));
                    }
                } else if let Some((since, moved, _)) = self.orbit_key.take() {
                    field.camera.end_orbit();
                    if !moved && since.elapsed() < SPACE_TAP {
                        if field.watching {
                            self.actions.push(UiAction::TogglePause);
                        } else if field.is_match {
                            if let Some(commander) = commander_of(&field.session.current, &field.map.blueprints) {
                                let index = field.session.current.units.binary_search_by_key(&commander, |unit| unit.id).expect("found in this list");
                                let unit = &field.session.current.units[index];
                                field.camera.look_at(raw_to_world(unit.x), raw_to_world(unit.y), 0.0);
                                self.selection.select(vec![commander]);
                            }
                        }
                    }
                }
            }
            // A watcher's keys: pause, whose sight, speed, and ally colors. No other key
            // gives orders.
            code if field.watching => {
                if key.pressed && !key.repeat {
                    let speed = field.session.driver.as_ref().map_or(1, SimDriver::speed);
                    match code {
                        KeyCode::KeyS if self.command_held => self.actions.push(UiAction::SaveReplay),
                        KeyCode::BracketLeft if field.is_replay => self.actions.push(UiAction::Seek(field.session.current.tick.saturating_sub(ui::TIMELINE_JUMP_TICKS))),
                        KeyCode::BracketRight if field.is_replay => self.actions.push(UiAction::Seek(field.session.current.tick + ui::TIMELINE_JUMP_TICKS)),
                        KeyCode::KeyV => self.actions.push(UiAction::SetView(ui::next_watch_view(field.watch_view))),
                        KeyCode::Minus => self.actions.push(UiAction::SetSpeed(ui::step_watch_speed(speed, false))),
                        KeyCode::Equal => self.actions.push(UiAction::SetSpeed(ui::step_watch_speed(speed, true))),
                        KeyCode::F9 => self.actions.push(UiAction::ToggleAllyColors),
                        KeyCode::Escape | KeyCode::F10 => self.actions.push(UiAction::OpenMenu),
                        _ => {}
                    }
                }
            }
            // Esc lets a held move go without giving it.
            KeyCode::Escape if key.pressed && self.held_move.is_some() => {
                self.held_move = None;
            }
            KeyCode::Escape if key.pressed && self.order_drag.is_some() => {
                self.order_drag = None;
                self.placing = None;
            }
            // Esc lets go of what is armed or being placed, then of the selection,
            // and with nothing left to let go of, opens the menu.
            KeyCode::Escape if key.pressed => {
                self.line_start = None;
                let was_armed = self.armed.take().is_some();
                self.patrol_points.clear();
                if self.placing.take().is_none() && !was_armed {
                    if self.selection.selected().is_empty() {
                        if !key.repeat {
                            self.actions.push(UiAction::OpenMenu);
                        }
                    } else {
                        self.selection.clear();
                    }
                }
            }
            KeyCode::F10 if key.pressed && !key.repeat => self.actions.push(UiAction::OpenMenu),
            // Ctrl (or Cmd) + S saves a replay of the match so far.
            KeyCode::KeyS if key.pressed && self.command_held && field.is_match => {
                if !key.repeat {
                    self.actions.push(UiAction::SaveReplay);
                }
            }
            // Ctrl (or Cmd) + P stops the clock. Its release is not a patrol tap.
            KeyCode::KeyP if key.pressed && self.command_held && field.is_match => {
                if !key.repeat {
                    self.pause_chord = true;
                    toggle_pause(field.session);
                }
            }
            KeyCode::KeyP if !key.pressed && self.pause_chord => self.pause_chord = false,
            KeyCode::KeyP => {
                if key.pressed {
                    self.patrol_held = true;
                } else {
                    self.patrol_held = false;
                    if !self.patrol_points.is_empty() {
                        // Points were placed while it was held: the patrol is already under way.
                        self.patrol_points.clear();
                    } else if ui::has_mobile_units(&field.session.current, self.selection.selected()) {
                        // A tap, with no points placed while holding it.
                        self.arm(ArmedOrder::Patrol);
                    } else if self.selection.selected().is_empty() {
                        self.feedback.show_rejected(None, "No units selected");
                    } else {
                        self.feedback.show_rejected(None, "Not available for this selection");
                    }
                }
            }
            // Control or Command saves a group, and the number alone brings it back.
            code if key.pressed && !key.repeat && field.is_match && hotkeys::group_for(code).is_some() => {
                let group = hotkeys::group_for(code).expect("just checked");
                if self.command_held {
                    if self.selection.selected().is_empty() {
                        // Saving nothing means forgetting what was saved.
                        if self.control_groups.clear(group) {
                            self.feedback.set_label(MarkerKind::Move, format!("Group {group} cleared"));
                        } else {
                            self.feedback.show_rejected(None, &format!("Group {group} is already empty"));
                        }
                    } else {
                        self.control_groups.store(group, self.selection.selected());
                        self.feedback.set_label(MarkerKind::Move, format!("Group {group} saved: {} units", self.selection.selected().len()));
                    }
                } else {
                    let members = self.control_groups.recall(group, &field.session.current.units).to_vec();
                    if members.is_empty() {
                        self.feedback.show_rejected(None, &format!("Group {group} is empty"));
                    } else {
                        // Pressing the key again straight away jumps the camera to the group.
                        if self.control_groups.recalled_twice(group, self.now()) {
                            if let Some([x, y]) = group_center(&members, &field.session.current.units) {
                                field.camera.look_at(x, y, 0.0);
                            }
                        }
                        self.selection.select(members);
                        self.let_go();
                    }
                }
            }
            // Ctrl+A selects the whole army: every unit that fights, or every unit if none does.
            KeyCode::KeyA if key.pressed && !key.repeat && self.command_held && field.is_match && !field.watching => {
                self.selection.select_all(&field.session.current.units, player_team());
                self.let_go();
            }
            // Ctrl+C arms a capture.
            KeyCode::KeyC if key.pressed && !key.repeat && self.command_held && field.is_match => {
                if ui::has_mobile_builders(&field.session.current, self.selection.selected(), &field.map.blueprints) {
                    self.arm(ArmedOrder::Capture);
                } else {
                    self.feedback.show_rejected(None, "No builders selected");
                }
            }
            // Ctrl+L loads land units into transports, at once with both selected.
            KeyCode::KeyL if key.pressed && !key.repeat && self.command_held && field.is_match => {
                if start_load(field.session, &self.selection, field.map, &mut self.feedback) {
                    self.arm(ArmedOrder::Load);
                }
            }
            // Ctrl+U unloads them.
            KeyCode::KeyU if key.pressed && !key.repeat && self.command_held && field.is_match => {
                if sim_engine::input::orders::selected_transports(self.selection.selected(), &field.session.current.units, &field.map.blueprints).is_empty() {
                    self.feedback.show_rejected(None, "No transports selected");
                } else if ui::loaded_transports(&field.session.current, self.selection.selected()).is_empty() {
                    self.feedback.show_rejected(None, "Nothing on board: load the transport first (Ctrl+L)");
                } else {
                    self.arm(ArmedOrder::Unload);
                }
            }
            // Ctrl+F arms a spread attack, beside attack-move's F.
            KeyCode::KeyF if key.pressed && !key.repeat && self.command_held && field.is_match => {
                if ui::has_mobile_units(&field.session.current, self.selection.selected()) {
                    self.arm(ArmedOrder::Spread);
                } else {
                    self.feedback.show_rejected(None, "No units selected that can move");
                }
            }
            // Ctrl+T arms a teleport, and Ctrl+K starts or stops a self-destruct.
            KeyCode::KeyT if key.pressed && !key.repeat && self.command_held && field.is_match => {
                if ui::teleporters(&field.session.current, self.selection.selected(), &field.map.blueprints).is_empty() {
                    self.feedback.show_rejected(None, "No units selected that can teleport");
                } else {
                    self.arm(ArmedOrder::Teleport);
                }
            }
            KeyCode::KeyK if key.pressed && !key.repeat && self.command_held && field.is_match => {
                let own: Vec<SimId> = self
                    .selection
                    .selected()
                    .iter()
                    .copied()
                    .filter(|id| field.session.current.units.binary_search_by_key(id, |unit| unit.id).is_ok_and(|index| field.session.current.units[index].team == player_team() && !field.session.current.units[index].ally))
                    .collect();
                if own.is_empty() {
                    self.feedback.show_rejected(None, "No units selected");
                } else {
                    let order = SimCommand::SelfDestruct { units: own };
                    self.feedback.show_orders(std::slice::from_ref(&order), None, &field.map.blueprints, "");
                    field.session.send(order);
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::headless::make_scenario;
    use super::super::map_info::read_map;
    use super::*;
    use sim_engine::sim::scenario::MapSource;

    /// A match at its first tick, with nothing running, and the player's hands on it.
    struct Table {
        session: Session,
        camera: Camera,
        map: MapInfo,
        hands: Hands,
        watching: bool,
    }

    impl Table {
        fn new() -> Self {
            let source = MapSource::Skirmish;
            let scenario = make_scenario(7, false, &source, false);
            let map = read_map(&source, &scenario);
            let session = Session::still(scenario.world.snapshot(), &scenario.world.players);
            let mut camera = Camera::new(map.map_units, [1440.0, 900.0]);
            let start = scenario.world.starts[0];
            camera.look_at(start.x.to_num(), start.y.to_num(), 900.0);
            camera.update(10.0, &map.heights);
            let hands = Hands::new(&map);
            Self { session, camera, map, hands, watching: false }
        }

        fn with<T>(&mut self, act: impl FnOnce(&mut Hands, &mut Field<'_>) -> T) -> T {
            let mut field =
                Field { session: &self.session, camera: &mut self.camera, map: &self.map, scale: 1.0, is_match: true, watching: self.watching, watch_view: None, is_replay: false };
            act(&mut self.hands, &mut field)
        }

        fn press(&mut self, code: KeyCode) -> bool {
            self.with(|hands, field| hands.key(field, Key { code, pressed: true, repeat: false }))
        }

        fn release(&mut self, code: KeyCode) {
            self.with(|hands, field| hands.key(field, Key { code, pressed: false, repeat: false }));
        }

        fn tap(&mut self, code: KeyCode) -> bool {
            let taken = self.press(code);
            self.release(code);
            taken
        }

        /// A tap of Space, which picks the commander up.
        fn pick_commander(&mut self) -> SimId {
            self.tap(KeyCode::Space);
            let commander = commander_of(&self.session.current, &self.map.blueprints).expect("the match has a commander");
            assert_eq!(self.hands.selection.selected(), [commander]);
            commander
        }
    }

    #[test]
    fn a_tap_of_space_picks_the_commander_and_a_turn_does_not() {
        let mut table = Table::new();
        table.pick_commander();
        table.hands.selection.clear();
        table.press(KeyCode::Space);
        table.hands.move_cursor([300.0, 200.0], &mut table.camera);
        table.release(KeyCode::Space);
        assert!(table.hands.selection.selected().is_empty(), "the mouse turned the camera, so it was no tap");
    }

    /// Until 2026-12-27 an arrow key held on leaving the window, whose coming up is never told,
    /// moved the view on until it was pressed again.
    #[test]
    fn leaving_the_window_lets_go_of_every_key() {
        let mut table = Table::new();
        table.press(KeyCode::ArrowLeft);
        table.press(KeyCode::Space);
        table.hands.patrol_held = true;
        table.hands.lose_focus(&mut table.camera);
        assert_eq!(table.hands.held_keys, [false; 4]);
        assert!(!table.hands.patrol_held && table.hands.orbit_key.is_none());
    }

    #[test]
    fn escape_lets_go_a_step_at_a_time_and_then_opens_the_menu() {
        let mut table = Table::new();
        table.pick_commander();
        table.hands.arm(ArmedOrder::Move);
        table.tap(KeyCode::Escape);
        assert!(table.hands.armed.is_none() && !table.hands.selection.selected().is_empty());
        table.tap(KeyCode::Escape);
        assert!(table.hands.selection.selected().is_empty() && table.hands.actions.is_empty());
        table.tap(KeyCode::Escape);
        assert!(matches!(table.hands.actions[..], [UiAction::OpenMenu]));
    }

    #[test]
    fn a_group_saved_comes_back() {
        let mut table = Table::new();
        let commander = table.pick_commander();
        table.hands.command_held = true;
        table.tap(KeyCode::Digit3);
        table.hands.command_held = false;
        table.hands.selection.clear();
        table.hands.arm(ArmedOrder::Move);
        table.tap(KeyCode::Digit3);
        assert_eq!(table.hands.selection.selected(), [commander]);
        assert!(table.hands.armed.is_none(), "picking units lets go of what was armed");
    }

    #[test]
    fn a_right_click_holds_the_move_until_the_button_comes_up() {
        let mut table = Table::new();
        table.pick_commander();
        table.hands.move_cursor([900.0, 500.0], &mut table.camera);
        table.with(Hands::press_right);
        assert!(table.hands.held_move.is_some());
        table.with(|hands, field| hands.release(field, MouseButton::Left));
        assert!(table.hands.held_move.is_some(), "another button coming up is not its own");
        table.with(|hands, field| hands.release(field, MouseButton::Right));
        assert!(table.hands.held_move.is_none());
    }

    #[test]
    fn a_right_click_cancels_what_is_armed_and_orders_nothing() {
        let mut table = Table::new();
        table.pick_commander();
        table.tap(KeyCode::KeyP);
        assert_eq!(table.hands.armed, Some(ArmedOrder::Patrol));
        table.with(Hands::press_right);
        assert!(table.hands.armed.is_none() && table.hands.held_move.is_none());
    }

    #[test]
    fn an_order_nothing_selected_can_do_is_not_armed() {
        let mut table = Table::new();
        table.hands.command_held = true;
        for code in [KeyCode::KeyT, KeyCode::KeyC, KeyCode::KeyF, KeyCode::KeyL, KeyCode::KeyU] {
            assert!(table.tap(code));
            assert!(table.hands.armed.is_none(), "{code:?}");
        }
    }

    #[test]
    fn a_watcher_gives_no_orders() {
        let mut table = Table::new();
        table.watching = true;
        for code in [KeyCode::KeyA, KeyCode::KeyP, KeyCode::Digit1, KeyCode::KeyQ] {
            assert!(table.tap(code), "{code:?} must not reach the build bar");
        }
        assert!(table.hands.armed.is_none() && table.hands.actions.is_empty() && table.hands.selection.selected().is_empty());
        table.tap(KeyCode::Space);
        assert!(matches!(table.hands.actions[..], [UiAction::TogglePause]));
    }

    #[test]
    fn a_key_with_no_work_here_is_left_for_the_interface() {
        let mut table = Table::new();
        for code in [KeyCode::KeyQ, KeyCode::Tab, KeyCode::F9, KeyCode::Enter] {
            assert!(!table.press(code), "{code:?}");
        }
    }
}
