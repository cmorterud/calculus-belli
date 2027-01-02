//! The player's hands on the match: what the mouse and the keys pick, arm, place and drag. The
//! orders themselves are given in `orders`. Nothing here draws or needs a window, so that tests
//! can press keys.

use std::time::Duration;

use sim_engine::input::feedback::{MarkerKind, OrderFeedback};
use sim_engine::input::hotkeys;
use sim_engine::input::orders::{
    assist_orders, attack_ground_orders, capture_orders, discharge_orders, launch_orders, line_cells, mobile_units, move_orders, pending_builds, placement_cell,
    placement_target, reclaim_orders, repair_orders, right_click_orders,
};
use sim_engine::input::selection::{ControlGroups, Selection, group_center};
use sim_engine::math::fp::{Fp, Vec2Fp};
use sim_engine::render::camera::Camera;
use sim_engine::sim::blueprints::{Blueprint, BlueprintId};
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::{BuildTask, SimId, Team};
use sim_engine::driver::SimDriver;
use sim_engine::templates::Held;
use sim_engine::ui::{self, ArmedOrder, DraggableOrder, OrderHandle, UiAction};
use web_time::Instant;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use super::map_info::MapInfo;
use super::orders::{
    ClickPlan, HeldMove, commander_of, drop_order, ground_point, issue_planned_orders, patrol_to_cursor, place_structures, place_template, right_click_refusal, spare_enhancing, start_load,
};
use super::session::{Session, player_team, toggle_pause};

/// How far the camera orbits for each pixel the mouse moves with Space held: across a wide
/// screen is most of a turn.
const ORBIT_RADIANS_PER_PIXEL: f64 = 0.004;
const ORBIT_DEGREES_PER_PIXEL: f64 = 0.08;
/// A press of Space shorter than this, with no orbit, is a tap.
const SPACE_TAP: Duration = Duration::from_millis(300);
/// A press that moves less than this is only a click: on an order's icon with Shift held, or
/// placing a structure without it, where far out a pixel can be a whole cell.
const MIN_DRAG_PIXELS: f64 = 6.0;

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

/// A structure being placed while the button is held, which a drag makes a row.
#[derive(Copy, Clone)]
pub struct RowDrag {
    /// The first structure's corner cell.
    pub start: (u32, u32),
    /// Where the cursor was when the button went down.
    pub pressed_at: [f64; 2],
    /// Whether Shift was held then, which queues the row after what the builders are doing.
    pub queued: bool,
}

impl RowDrag {
    /// The corner cells of every structure letting go would place, with the cursor at `cursor`
    /// and over the cell `end`.
    pub fn cells(&self, unit: &Blueprint, cursor: [f64; 2], end: (u32, u32)) -> Vec<(u32, u32)> {
        // Deposits are never in a row, so an extractor stays where it snapped.
        let single = unit.requires_deposit || unit.requires_vent;
        let only_clicked = !self.queued && (cursor[0] - self.pressed_at[0]).hypot(cursor[1] - self.pressed_at[1]) < MIN_DRAG_PIXELS;
        if single || only_clicked { vec![self.start] } else { line_cells(self.start, end, unit.footprint) }
    }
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
    /// A build template taken up, to place with the next click.
    pub template: Option<Held>,
    pub armed: Option<ArmedOrder>,
    /// The structure or row of them being placed, while the button is held.
    pub row: Option<RowDrag>,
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
    /// The middle button held, which drags the map along with the pointer.
    pub dragging_map: bool,
    /// The idle engineer and the idle factory the keys last went to, to go on from.
    last_idle: [Option<SimId>; 2],
}

/// What a press of an idle key looks for: engineers or factories with nothing to do.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum IdleKind {
    Engineers,
    Factories,
}

impl Hands {
    pub fn new(map: &MapInfo) -> Self {
        let mut selection = Selection::default();
        selection.set_armed(sim_engine::input::selection::army_table(&map.blueprints));
        selection.set_commanders(sim_engine::input::selection::commander_table(&map.blueprints));
        Self {
            selection,
            placing: None,
            template: None,
            armed: None,
            row: None,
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
            dragging_map: false,
            last_idle: [None; 2],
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
        self.template = None;
        self.row = None;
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

    /// Takes a build template up, to place with the next click.
    pub fn hold_template(&mut self, held: Held) {
        self.let_go();
        self.template = Some(held);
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
        self.row = None;
        self.dragging_map = false;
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
        } else if self.dragging_map {
            camera.drag(self.selection.cursor(), to);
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
            if (cursor[0] - start[0]).hypot(cursor[1] - start[1]) < MIN_DRAG_PIXELS {
                // Barely moved, so this was a Shift-click on whatever is there.
                self.selection.begin_drag();
                self.finish_selecting(field);
            } else {
                drop_order(field.session, &self.selection, field.camera, field.map, &mut self.feedback, &handle, field.scale);
            }
            return;
        }
        if let (Some(row), Some(blueprint)) = (self.row.take(), self.placing) {
            let unit = field.map.blueprints.get(blueprint);
            let cursor = self.selection.cursor();
            let end = field.camera.screen_to_ground(cursor, &field.map.heights).map_or(row.start, |ground| placement_cell(ground, unit.footprint));
            let cells = row.cells(unit, cursor, end);
            let placed = place_structures(field.session, &self.selection, field.map, &mut self.feedback, blueprint, &cells, row.queued);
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

    /// The left button gone down: gives what is armed, takes hold of what is being placed, or
    /// starts selecting.
    pub fn press_left(&mut self, field: &mut Field<'_>) {
        if let Some(order) = self.armed {
            self.give_armed(field, order);
        } else if let Some(held) = &self.template {
            if place_template(field.session, &self.selection, field.camera, field.map, &mut self.feedback, &held.template, self.shift_held) && !self.shift_held {
                self.template = None;
            }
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
                // Placed on release, as one building or a row if the mouse moved.
                self.row = Some(RowDrag { start: cell, pressed_at: self.selection.cursor(), queued: self.shift_held });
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
        self.row = None;
        if self.held_move.as_ref().is_some_and(|held| held.button == MouseButton::Left) {
            // Right-click lets a held move go without giving it.
            self.held_move = None;
        } else if self.order_drag.take().is_some() {
            // Right-click cancels the drag, and the order stays where it was.
            self.placing = None;
        } else if self.armed.take().is_some() || self.placing.take().is_some() || self.template.take().is_some() {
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
            let reason = if self.alt_held { "The selected units cannot do that" } else { right_click_refusal(field.session, &self.selection, field.camera, field.map, "The selected units cannot do that") };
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
                let reason = right_click_refusal(field.session, &self.selection, field.camera, field.map, "Nothing selected can fire at that");
                if self.click_order(field, false, reason, attack_ground_orders) && !self.shift_held {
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
            ArmedOrder::Reclaim => {
                if self.click_order(field, self.shift_held, "Click a wreck, tree or rock, or one of your own units other than a commander", reclaim_orders) && !self.shift_held {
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

    /// Selects the commander and looks at it.
    fn go_to_commander(&mut self, field: &mut Field<'_>) {
        if let Some(commander) = commander_of(&field.session.current, &field.map.blueprints) {
            self.go_to(field, commander);
        }
    }

    /// Selects a unit and looks at it, from as high as the camera is.
    fn go_to(&mut self, field: &mut Field<'_>, id: SimId) {
        if let Some([x, y]) = group_center(&[id], &field.session.current.units) {
            field.camera.look_at(x, y, 0.0);
            self.selection.select(vec![id]);
        }
    }

    /// Goes to the next engineer or factory with nothing to do: the closest to the middle of the
    /// view first, then on through the rest by age. With Shift, selects them all from where the
    /// view is.
    fn go_to_idle(&mut self, field: &mut Field<'_>, kind: IdleKind) {
        let snapshot = &field.session.current;
        let (idle, none, last) = match kind {
            IdleKind::Engineers => (&snapshot.idle_engineers, "No engineers with nothing to do", &mut self.last_idle[0]),
            IdleKind::Factories => (&snapshot.idle_factories, "No factories with nothing to build", &mut self.last_idle[1]),
        };
        let idle: Vec<SimId> = idle.iter().copied().filter(|id| snapshot.units.binary_search_by_key(id, |unit| unit.id).is_ok()).collect();
        if idle.is_empty() {
            self.feedback.show_rejected(None, none);
            return;
        }
        if self.shift_held {
            self.selection.select(idle);
            self.let_go();
            return;
        }
        // On from the one it went to last, while that is still what is selected.
        let going_on = last.filter(|last| self.selection.selected() == [*last]);
        let next = match going_on {
            Some(last) => idle.iter().copied().find(|&id| id > last).or(idle.first().copied()),
            None => ui::closest_unit(snapshot, &idle, field.camera.focus()),
        };
        let Some(next) = next else {
            return;
        };
        *last = Some(next);
        self.go_to(field, next);
        self.let_go();
    }

    fn change_speed(&mut self, field: &Field<'_>, faster: bool) {
        if field.session.online.is_some() {
            self.feedback.show_rejected(None, "An online match runs at one speed for everyone");
        } else if let Some(driver) = field.session.driver.as_ref() {
            let speed = ui::step_match_speed(driver.speed(), faster);
            self.actions.push(UiAction::SetSpeed(speed));
            self.feedback.set_label(MarkerKind::Move, if speed == 1 { "Usual speed".to_string() } else { format!("{speed} times the usual speed") });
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
                            self.go_to_commander(field);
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
                        KeyCode::KeyL if field.session.spectating.is_some() => self.actions.push(UiAction::CatchUp),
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
                self.row = None;
                let was_armed = self.armed.take().is_some() | self.template.take().is_some();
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
                    } else if ui::has_mobile_units(&field.session.current, self.selection.selected()) || ui::factory_menu(&field.session.current, self.selection.selected(), &field.map.blueprints).is_some() {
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
                    } else if self.shift_held {
                        // With Shift, the group joins what is selected.
                        self.selection.add(&members);
                        self.let_go();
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
            // Ctrl+Z selects every unit, anywhere, of the kinds selected.
            KeyCode::KeyZ if key.pressed && !key.repeat && self.command_held && field.is_match => {
                if self.selection.select_same_kinds(&field.session.current.units, player_team()) {
                    self.let_go();
                } else {
                    self.feedback.show_rejected(None, "No units selected");
                }
            }
            // Ctrl+B selects every engineer.
            KeyCode::KeyB if key.pressed && !key.repeat && self.command_held && field.is_match => {
                let engineers = ui::engineers(&field.session.current, player_team(), &field.map.blueprints);
                if engineers.is_empty() {
                    self.feedback.show_rejected(None, "No engineers");
                } else {
                    self.selection.select(engineers);
                    self.let_go();
                }
            }
            // , jumps to the commander, as a tap of Space does. . goes to the next engineer with
            // nothing to do, and / to the next factory; with Shift, each selects all of them.
            KeyCode::Comma if key.pressed && !key.repeat && field.is_match => self.go_to_commander(field),
            KeyCode::Period if key.pressed && !key.repeat && field.is_match => self.go_to_idle(field, IdleKind::Engineers),
            KeyCode::Slash if key.pressed && !key.repeat && field.is_match => self.go_to_idle(field, IdleKind::Factories),
            // Shift+T takes up a build template, or with buildings selected saves them as one. R
            // turns the one in hand.
            KeyCode::KeyT if key.pressed && self.shift_held && !self.command_held && field.is_match => {
                if !key.repeat {
                    self.actions.push(UiAction::NextTemplate);
                }
            }
            KeyCode::KeyR if key.pressed && !self.alt_held && !self.command_held && self.template.is_some() => {
                if let Some(held) = self.template.as_mut().filter(|_| !key.repeat) {
                    held.template = held.template.turned(&field.map.blueprints);
                }
            }
            // Alt+R shows or hides what is worth reclaiming.
            KeyCode::KeyR if key.pressed && self.alt_held && field.is_match => {
                if !key.repeat {
                    self.actions.push(UiAction::ToggleReclaimValues);
                }
            }
            // The number pad's + and -, or Alt with + and -, speed a match against the AI up and
            // back down. Online, everyone's clock is one.
            KeyCode::NumpadAdd | KeyCode::NumpadSubtract if key.pressed && field.is_match => self.change_speed(field, key.code == KeyCode::NumpadAdd),
            KeyCode::Equal | KeyCode::Minus if key.pressed && self.alt_held && field.is_match => self.change_speed(field, key.code == KeyCode::Equal),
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

    /// Presses the left button at one spot beside the commander and lets go at another, with a
    /// power generator to place. Returns how many were ordered, and whether they were queued.
    fn place_generators(table: &mut Table, from: [f64; 2], to: [f64; 2]) -> (usize, bool) {
        let generator = table.map.blueprints.id("power_generator");
        table.hands.begin_placing(generator);
        table.hands.feedback = OrderFeedback::default();
        table.hands.move_cursor(from, &mut table.camera);
        table.with(Hands::press_left);
        let queued = table.hands.row.expect("the press takes hold of it").queued;
        assert!(table.hands.feedback.markers().is_empty(), "nothing is ordered until the button comes up");
        table.hands.move_cursor(to, &mut table.camera);
        table.with(|hands, field| hands.release(field, MouseButton::Left));
        let markers = table.hands.feedback.markers();
        assert!(markers.iter().all(|marker| marker.kind == MarkerKind::Build));
        (markers.len(), queued)
    }

    /// Cody, 2027-01-02: a row took Shift, and a plain click built one where it was pressed.
    #[test]
    fn a_plain_drag_builds_a_row_and_a_plain_click_builds_one() {
        let mut table = Table::new();
        table.pick_commander();
        let (from, to) = ([800.0, 300.0], [1000.0, 300.0]);
        let (row, queued) = place_generators(&mut table, from, to);
        assert!(row > 2 && !queued, "{row} placed, queued {queued}");
        assert!(table.hands.placing.is_none() && table.hands.row.is_none());
        table.hands.shift_held = true;
        assert_eq!(place_generators(&mut table, from, to), (row, true), "the same row with Shift, after what the builders are doing");
        assert!(table.hands.placing.is_some(), "Shift keeps placing");
        // Far out, a hand that shakes crosses cells without meaning a row.
        table.camera.zoom(-20.0, None);
        table.camera.update(10.0, &table.map.heights);
        let (from, to) = ([760.0, 400.0], [764.0, 400.0]);
        assert!(place_generators(&mut table, from, to).0 > 1, "the shake crosses cells");
        table.hands.shift_held = false;
        assert_eq!(place_generators(&mut table, from, to), (1, false));
        assert!(table.hands.placing.is_none());
    }

    #[test]
    fn a_row_under_way_is_dropped_by_a_right_click_escape_or_leaving() {
        let drops: [fn(&mut Table); 3] = [|table| table.with(Hands::press_right), |table| { table.tap(KeyCode::Escape); }, |table| table.hands.lose_focus(&mut table.camera)];
        for drop_it in drops {
            let mut table = Table::new();
            table.pick_commander();
            table.hands.begin_placing(table.map.blueprints.id("power_generator"));
            table.hands.move_cursor([800.0, 300.0], &mut table.camera);
            table.with(Hands::press_left);
            drop_it(&mut table);
            table.with(|hands, field| hands.release(field, MouseButton::Left));
            assert!(table.hands.row.is_none() && table.hands.feedback.markers().is_empty());
        }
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

    /// Three engineers with nothing to do, 200 apart east of the commander, as ids 1001 to 1003.
    fn with_idle_engineers(table: &mut Table) -> [SimId; 3] {
        let engineer = table.map.blueprints.id("t1_engineer").0;
        let ids = [SimId(1001), SimId(1002), SimId(1003)];
        let commander = commander_of(&table.session.current, &table.map.blueprints).unwrap();
        let snapshot = std::sync::Arc::make_mut(&mut table.session.current);
        let mut unit = *snapshot.units.iter().find(|unit| unit.id == commander).unwrap();
        unit.blueprint = engineer;
        for id in ids {
            unit.id = id;
            unit.x += 200 << 12;
            snapshot.units.push(unit);
        }
        snapshot.idle_engineers = ids.to_vec();
        ids
    }

    #[test]
    fn full_stop_goes_round_the_idle_engineers_and_with_shift_takes_them_all() {
        let mut table = Table::new();
        let ids = with_idle_engineers(&mut table);
        let mut seen = Vec::new();
        for _ in 0..4 {
            table.tap(KeyCode::Period);
            let [selected] = table.hands.selection.selected() else { panic!("one at a time") };
            seen.push(*selected);
            let at = group_center(&[*selected], &table.session.current.units).unwrap();
            assert!((table.camera.focus()[0] - at[0]).abs() < 1.0, "the view goes to it");
        }
        assert_eq!(seen, [ids[0], ids[1], ids[2], ids[0]], "the closest first, then round");
        let view = table.camera.focus();
        table.hands.shift_held = true;
        table.tap(KeyCode::Period);
        assert_eq!(table.hands.selection.selected(), ids);
        assert_eq!(table.camera.focus(), view, "the view stays");
        table.hands.shift_held = false;
        table.tap(KeyCode::Slash);
        assert_eq!(table.hands.selection.selected(), ids, "no idle factory, so nothing changes");
    }

    #[test]
    fn shift_and_a_number_adds_the_group() {
        let mut table = Table::new();
        let ids = with_idle_engineers(&mut table);
        table.hands.control_groups.store(1, &ids[..1]);
        table.hands.selection.select(vec![ids[2]]);
        table.hands.shift_held = true;
        table.tap(KeyCode::Digit1);
        assert_eq!(table.hands.selection.selected(), [ids[0], ids[2]]);
        table.hands.shift_held = false;
        table.hands.command_held = true;
        table.tap(KeyCode::KeyZ);
        assert_eq!(table.hands.selection.selected(), ids, "Ctrl+Z takes in every one of the type");
    }

    #[test]
    fn the_middle_button_drags_the_map() {
        let mut table = Table::new();
        let before = table.camera.focus();
        table.with(|hands, field| {
            hands.move_cursor([700.0, 450.0], field.camera);
            hands.dragging_map = true;
            hands.move_cursor([600.0, 450.0], field.camera);
            hands.dragging_map = false;
        });
        let after = table.camera.focus();
        assert!(after[0] > before[0] + 10.0, "dragged left, the view goes east: {before:?} to {after:?}");
        table.with(|hands, field| hands.move_cursor([300.0, 450.0], field.camera));
        assert_eq!(table.camera.focus(), after, "let go, it stays");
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
