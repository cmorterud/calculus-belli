//! Turning clicks and buttons into orders for the match. What each click means is worked out in
//! `input::orders`; here it is sent, shown and spoken.

use sim_engine::audio;
use sim_engine::input::feedback::{MarkerKind, OrderFeedback};
use sim_engine::input::orders::{PendingBuild, RightClick, SENT_ASHORE, formation_commands, leave_out_ships_sent_ashore, mobile_units, move_orders, only_ships_sent_ashore, pending_builds, placement_is_valid, placement_target, queued_commands, right_click_orders, spread_aircraft, would_be_shut_in};
use sim_engine::input::selection::Selection;
use sim_engine::math::fp::{Fp, Vec2Fp};
use sim_engine::render::camera::{Camera, HeightField};
use sim_engine::sim::blueprints::{BlueprintDb, BlueprintId};
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::{BuildTask, OrderKind, SimId};
use sim_engine::sim::config::TERRAIN_CELL_UNITS;
use sim_engine::sim::world::SimSnapshot;
use sim_engine::templates::{Fit, Spot, Template};
use sim_engine::ui::{self, DraggableOrder, OrderHandle};

use winit::event::MouseButton;

use super::map_info::MapInfo;
use super::session::{Session, player_team};

/// Works out the orders of a click.
pub type ClickPlan = fn(&RightClick<'_>) -> Vec<SimCommand>;

/// The builders in a selection that can build a blueprint.
fn builders_for(selected: &[SimId], snapshot: &SimSnapshot, blueprints: &BlueprintDb, blueprint: BlueprintId) -> Vec<SimId> {
    selected
        .iter()
        .copied()
        .filter(|id| {
            snapshot.units.binary_search_by_key(id, |unit| unit.id).is_ok_and(|index| {
                let unit = &snapshot.units[index];
                unit.blueprint != u16::MAX && blueprints.get(BlueprintId(unit.blueprint)).builds.contains(&blueprint)
            })
        })
        .collect()
}

pub fn commander_of(snapshot: &SimSnapshot, blueprints: &BlueprintDb) -> Option<SimId> {
    snapshot
        .units
        .iter()
        .find(|unit| unit.team == player_team() && !unit.ally && unit.blueprint != u16::MAX && blueprints.get(BlueprintId(unit.blueprint)).is_commander())
        .map(|unit| unit.id)
}

/// Puts an order that was dragged where the cursor is now, if the normal rules allow it there.
pub fn drop_order(session: &Session, selection: &Selection, camera: &Camera, map: &MapInfo, feedback: &mut OrderFeedback, handle: &OrderHandle, pixels_per_point: f64) {
    let cursor = selection.cursor();
    let ground = camera.screen_to_ground(cursor, &map.heights);
    let Some(point) = ground else {
        feedback.show_rejected(None, "Can't move an order off the map");
        return;
    };
    let goal = Vec2Fp::new(Fp::from_num(point[0]), Fp::from_num(point[1]));
    let position = ground_point(ground, &map.heights);
    let orders = match &handle.order {
        DraggableOrder::Walk { units, task } => {
            // It is one order for all of them, so a spot any of them cannot go to leaves it be.
            let attack = matches!(task, BuildTask::Walk { order, .. } if order.kind == OrderKind::AttackMove);
            let mut going = units.clone();
            leave_out_ships_sent_ashore(&mut going, &session.current.units, &map.blueprints, Some(&map.reach), [point[0], point[1]], attack);
            if going.len() < units.len() {
                feedback.show_rejected(position, SENT_ASHORE);
                return;
            }
            vec![SimCommand::MoveOrder { units: units.clone(), task: *task, goal }]
        }
        DraggableOrder::Rally { factories, index } => factories.iter().map(|factory| SimCommand::MoveRally { factory: *factory, index: *index, point: goal }).collect(),
        DraggableOrder::Build { units, task } => {
            let BuildTask::Build { blueprint, .. } = *task else {
                return;
            };
            let pending = pending_without(pending_builds(&session.current), handle);
            let target = placement_target(&map.placement_map(), blueprint, cursor, ground, camera, &map.heights, &session.current.units, &pending, pixels_per_point);
            match target.filter(|cell| placement_is_valid(&map.placement_map(), blueprint, *cell, &session.current.units, &pending)) {
                Some((cell_x, cell_y)) => vec![SimCommand::MoveBuild { units: units.clone(), task: *task, cell_x, cell_y }],
                // The order stays where it was.
                None => {
                    feedback.show_rejected(position, "Can't build there");
                    return;
                }
            }
        }
    };
    feedback.show_orders(&orders, position, &map.blueprints, "");
    for order in orders {
        session.send(order);
    }
}

/// Queued builds, apart from the one being dragged, which must not block its own new spot.
pub fn pending_without(mut pending: Vec<PendingBuild>, handle: &OrderHandle) -> Vec<PendingBuild> {
    pending.retain(|build| (build.center[0] - handle.position[0]).abs() + (build.center[1] - handle.position[1]).abs() > 0.01);
    pending
}

/// Orders the selection from a click using `plan`, and shows what happened.
/// Returns whether anything was ordered.
#[allow(clippy::too_many_arguments)]
pub fn issue_planned_orders(
    session: &Session,
    selection: &Selection,
    camera: &Camera,
    map: &MapInfo,
    feedback: &mut OrderFeedback,
    attack_move: bool,
    queued: bool,
    formation: bool,
    reason: &str,
    plan: ClickPlan,
) -> bool {
    let (orders, ground) = plan_click_orders(session, selection, camera, map, attack_move, queued, formation, plan);
    send_orders(session, selection, map, feedback, orders, ground, reason)
}

/// The Load order, from its button or Ctrl+L. With land units and transports both selected, the
/// land units board at once, shared out among the transports, and nothing is armed. Otherwise,
/// true if Load should be armed for a click on what to load or what to board.
pub fn start_load(session: &Session, selection: &Selection, map: &MapInfo, feedback: &mut OrderFeedback) -> bool {
    use sim_engine::input::orders::{load_selection, selected_riders, selected_transports};
    let selected = selection.selected();
    let units = &session.current.units;
    if !selected_riders(selected, units, &map.blueprints).is_empty() && !selected_transports(selected, units, &map.blueprints).is_empty() {
        let orders = load_selection(selected, units, &map.blueprints, &session.current.cargo);
        if orders.is_empty() {
            feedback.show_rejected(None, "No room aboard the selected transports");
        } else {
            let (orders, held) = spare_enhancing(session, orders);
            let reason = if held { sim_engine::input::orders::ENHANCING_HELD } else { "" };
            feedback.show_orders(&orders, None, &map.blueprints, reason);
            for order in orders {
                session.send(order);
            }
        }
        return false;
    }
    if ui::can_load(&session.current, selected, &map.blueprints) {
        return true;
    }
    feedback.show_rejected(None, "Select land units and a transport: build one at an air factory");
    false
}

/// A click where the cursor is.
fn click_at_cursor<'a>(session: &'a Session, selection: &'a Selection, camera: &'a Camera, map: &'a MapInfo, attack_move: bool) -> RightClick<'a> {
    RightClick {
        selected: selection.selected(),
        units: &session.current.units,
        wrecks: &session.current.wrecks,
        blueprints: &map.blueprints,
        team: player_team(),
        camera,
        cursor: selection.cursor(),
        ground: camera.screen_to_ground(selection.cursor(), &map.heights),
        attack_move,
        contacts: &session.current.contacts,
        surfaced: &session.current.surfaced,
        water: map.water(),
        reach: Some(&map.reach),
    }
}

/// The orders a click gives the selection using `plan`, and the ground under the cursor.
#[allow(clippy::too_many_arguments)]
fn plan_click_orders(
    session: &Session,
    selection: &Selection,
    camera: &Camera,
    map: &MapInfo,
    attack_move: bool,
    queued: bool,
    formation: bool,
    plan: ClickPlan,
) -> (Vec<SimCommand>, Option<[f64; 2]>) {
    let click = click_at_cursor(session, selection, camera, map, attack_move);
    let ground = click.ground;
    let orders = plan(&click);
    let orders = if queued { queued_commands(orders) } else { orders };
    let orders = if formation { formation_commands(orders) } else { orders };
    let orders = if attack_move && !formation { spread_aircraft(orders, &session.current.units, &map.blueprints) } else { orders };
    (orders, ground)
}

/// Why a right-click would give no orders: over an enemy that nothing selected can ever fire
/// at, from anywhere it can go, it is out of reach, or behind a hill. `otherwise` for the rest.
pub fn right_click_refusal(session: &Session, selection: &Selection, camera: &Camera, map: &MapInfo, otherwise: &'static str) -> &'static str {
    let click = RightClick { ground: None, ..click_at_cursor(session, selection, camera, map, false) };
    match sim_engine::input::orders::right_click_target(&click) {
        Some(sim_engine::input::orders::PointerTarget::OutOfReach) => "Out of reach: the selected units cannot hit that from anywhere they can go",
        Some(sim_engine::input::orders::PointerTarget::GroundInTheWay) => "Ground in the way: the selected units have no clear shot at that from anywhere they can go",
        _ => otherwise,
    }
}

/// The sound of an order, by what the click did.
pub const fn order_cue(kind: MarkerKind) -> audio::Cue {
    match kind {
        MarkerKind::Move | MarkerKind::Rally | MarkerKind::Patrol => audio::Cue::Move,
        MarkerKind::AttackMove | MarkerKind::Attack => audio::Cue::Attack,
        MarkerKind::Support => audio::Cue::Support,
        MarkerKind::Build => audio::Cue::Build,
        MarkerKind::Rejected => audio::Cue::Refused,
    }
}

/// Sends orders planned from a click, and shows what happened. Returns whether anything was ordered.
fn send_orders(session: &Session, selection: &Selection, map: &MapInfo, feedback: &mut OrderFeedback, orders: Vec<SimCommand>, ground: Option<[f64; 2]>, reason: &str) -> bool {
    let (orders, held) = spare_enhancing(session, orders);
    let reason = if selection.selected().is_empty() {
        "No units selected"
    } else if held && orders.is_empty() {
        sim_engine::input::orders::ENHANCING_HELD
    } else {
        reason
    };
    feedback.show_orders(&orders, ground_point(ground, &map.heights), &map.blueprints, reason);
    let ordered = !orders.is_empty();
    for order in orders {
        session.send(order);
    }
    ordered
}

/// The orders, made safe for your units being enhanced or upgraded in place, such as a
/// commander: only Stop cancels that.
pub fn spare_enhancing(session: &Session, orders: Vec<SimCommand>) -> (Vec<SimCommand>, bool) {
    let upgrading = session.current.units.iter().filter(|unit| unit.team == player_team() && !unit.is_structure && unit.upgrade.is_some()).map(|unit| unit.id);
    let enhancing: Vec<SimId> = session.current.enhancing.iter().map(|&(id, _, _)| id).chain(upgrading).collect();
    sim_engine::input::orders::leave_enhancing_alone(orders, &enhancing)
}

/// A move whose button is still down: it goes when the button comes up. Held past
/// `MOVE_PREVIEW_HOLD_SECONDS`, or dragged, it shows where each unit will end up, and the way
/// the pointer is dragged from where it was pressed turns the group to face that way.
pub struct HeldMove {
    pub button: MouseButton,
    pub orders: Vec<SimCommand>,
    /// Where the move goes, on the ground.
    pub ground: [f64; 2],
    /// Where on the screen the button went down.
    pressed_at: [f64; 2],
    /// When the button went down, on the selection clock.
    since: f64,
    pub reason: &'static str,
}

impl HeldMove {
    /// Plans a click's orders and, if they are moves to a place, holds them until the button
    /// comes up. Anything else is sent at once, as before. Returns the held move, if any, and
    /// whether anything was ordered.
    #[allow(clippy::too_many_arguments)]
    pub fn press(
        session: &Session,
        selection: &Selection,
        camera: &Camera,
        map: &MapInfo,
        feedback: &mut OrderFeedback,
        button: MouseButton,
        now: f64,
        (attack_move, queued, formation): (bool, bool, bool),
        reason: &'static str,
        plan: ClickPlan,
    ) -> (Option<Self>, bool) {
        let (orders, ground) = plan_click_orders(session, selection, camera, map, attack_move, queued, formation, plan);
        match ground {
            Some(ground) if orders.iter().any(sim_engine::input::orders::takes_facing) => (Some(Self { button, orders, ground, pressed_at: selection.cursor(), since: now, reason }), true),
            _ => {
                let click = click_at_cursor(session, selection, camera, map, attack_move);
                let reason = if only_ships_sent_ashore(&click) { SENT_ASHORE } else { reason };
                (None, send_orders(session, selection, map, feedback, orders, ground, reason))
            }
        }
    }

    /// The way dragged, if the pointer has moved far enough.
    pub fn facing(&self, camera: &Camera, map: &MapInfo, cursor: [f64; 2]) -> Option<[f64; 2]> {
        sim_engine::input::orders::drag_facing(self.ground, camera.screen_to_ground(cursor, &map.heights), self.pressed_at, cursor)
    }

    /// Whether to show where the units will end up: held long enough, or dragged.
    pub fn previewing(&self, camera: &Camera, map: &MapInfo, cursor: [f64; 2], now: f64) -> bool {
        now - self.since >= sim_engine::input::orders::MOVE_PREVIEW_HOLD_SECONDS || self.facing(camera, map, cursor).is_some()
    }

    /// The button came up: a quick click's move goes as it always has, and one held long
    /// enough to show its preview, or dragged, goes just as the preview showed it.
    pub fn release(self, session: &Session, selection: &Selection, camera: &Camera, map: &MapInfo, feedback: &mut OrderFeedback, now: f64) {
        let orders = if self.previewing(camera, map, selection.cursor(), now) {
            let facing = self.facing(camera, map, selection.cursor());
            sim_engine::input::orders::held_commands(self.orders, facing, &session.current.units, &map.blueprints)
        } else {
            self.orders
        };
        send_orders(session, selection, map, feedback, orders, Some(self.ground), self.reason);
    }
}

/// Orders the selection to a point picked on the minimap: a move, or with Alt an attack-move.
/// Nothing on the map is under the cursor, so it never attacks, assists, or reclaims.
#[allow(clippy::too_many_arguments)]
pub fn issue_minimap_order(session: &Session, selection: &Selection, camera: &Camera, map: &MapInfo, feedback: &mut OrderFeedback, point: [f64; 2], attack_move: bool, queued: bool, formation: bool) {
    let ground = Some(point);
    let click = RightClick {
        selected: selection.selected(),
        units: &session.current.units,
        wrecks: &session.current.wrecks,
        blueprints: &map.blueprints,
        team: player_team(),
        camera,
        cursor: [f64::MIN, f64::MIN],
        ground,
        attack_move,
        contacts: &[],
        surfaced: &session.current.surfaced,
        water: map.water(),
        reach: Some(&map.reach),
    };
    let orders = if attack_move { right_click_orders(&click) } else { move_orders(&click) };
    let orders = if queued { queued_commands(orders) } else { orders };
    let orders = if formation { formation_commands(orders) } else { orders };
    let orders = if attack_move && !formation { spread_aircraft(orders, &session.current.units, &map.blueprints) } else { orders };
    let (orders, held) = spare_enhancing(session, orders);
    let reason = if selection.selected().is_empty() {
        "No units selected"
    } else if held && orders.is_empty() {
        sim_engine::input::orders::ENHANCING_HELD
    } else if only_ships_sent_ashore(&click) {
        SENT_ASHORE
    } else {
        "The selected units cannot move"
    };
    feedback.show_orders(&orders, ground_point(ground, &map.heights), &map.blueprints, reason);
    for order in orders {
        session.send(order);
    }
}

/// Adds a patrol point under the cursor, and shows what to do next.
/// Sends the selection on patrol to the point under the cursor: from where each unit is, or with
/// `queued`, from where its queue ends, or, if it is already on patrol, onto the end of its loop.
/// Returns whether there was ground there that any of them can go to.
pub fn patrol_to_cursor(session: &Session, selection: &Selection, camera: &Camera, map: &MapInfo, feedback: &mut OrderFeedback, queued: bool) -> bool {
    let ground = camera.screen_to_ground(selection.cursor(), &map.heights);
    let Some(point) = ground else {
        return false;
    };
    let mut units = mobile_units(selection.selected(), &session.current.units, &map.blueprints);
    let any = !units.is_empty();
    // Factories have what they make patrol.
    let rallies = sim_engine::input::orders::patrol_rally_orders(selection.selected(), &session.current.units, &map.blueprints, [point[0], point[1]], queued);
    if !rallies.is_empty() {
        feedback.show_orders(&rallies, ground_point(ground, &map.heights), &map.blueprints, "");
        for order in rallies {
            session.send(order);
        }
        if !any {
            return true;
        }
    }
    leave_out_ships_sent_ashore(&mut units, &session.current.units, &map.blueprints, Some(&map.reach), [point[0], point[1]], false);
    if any && units.is_empty() {
        feedback.show_rejected(ground_point(ground, &map.heights), SENT_ASHORE);
        return false;
    }
    if let Some(position) = ground_point(ground, &map.heights) {
        feedback.add_marker(MarkerKind::Patrol, position, None);
    }
    let mut points = vec![Vec2Fp::new(Fp::from_num(point[0]), Fp::from_num(point[1]))];
    start_patrol(session, units, map, feedback, &mut points, queued);
    true
}

/// Sends the selection on patrol through the points so far.
/// Sends a patrol through the clicked points, starting where each unit is, or with Shift, where
/// it will be once its queued orders are done, so that it walks back there each time round.
fn start_patrol(session: &Session, units: Vec<SimId>, map: &MapInfo, feedback: &mut OrderFeedback, points: &mut Vec<Vec2Fp>, queued: bool) {
    let points = std::mem::take(points);
    if units.is_empty() {
        feedback.show_rejected(None, "No units selected that can patrol");
        return;
    }
    let (orders, held) = spare_enhancing(session, sim_engine::input::orders::patrol_commands(&units, &session.current, &points, queued));
    let units: Vec<SimId> = units.into_iter().filter(|id| orders.iter().any(|order| matches!(order, SimCommand::Patrol { units, .. } if units.contains(id)))).collect();
    if units.is_empty() {
        feedback.show_rejected(None, if held { sim_engine::input::orders::ENHANCING_HELD } else { "No units selected that can patrol" });
        return;
    }
    // One line for the whole group, as if it were one order, counting each unit's own start.
    let summary = SimCommand::Patrol { units: units.clone(), points: std::iter::once(Vec2Fp::ZERO).chain(points.iter().copied()).collect(), queued };
    feedback.show_orders(std::slice::from_ref(&summary), None, &map.blueprints, "");
    for order in orders {
        session.send(order);
    }
}

pub fn stop_selection(session: &Session, selection: &Selection, feedback: &mut OrderFeedback) {
    if selection.selected().is_empty() {
        feedback.show_rejected(None, "No units selected");
    } else {
        feedback.set_label(MarkerKind::Move, format!("Stop: {} units", selection.selected().len()));
        session.send(SimCommand::Stop { units: selection.selected().to_vec() });
    }
}

/// Orders structures at each cell that can take one, and shows what happened.
/// Returns whether anything was ordered.
pub fn place_structures(
    session: &Session,
    selection: &Selection,
    map: &MapInfo,
    feedback: &mut OrderFeedback,
    blueprint: BlueprintId,
    cells: &[(u32, u32)],
    queued: bool,
) -> bool {
    let unit = map.blueprints.get(blueprint);
    let cell_units = f64::from(TERRAIN_CELL_UNITS);
    let position_of = |cell: (u32, u32)| {
        let half = f64::from(unit.footprint) * cell_units * 0.5;
        let (x, y) = (f64::from(cell.0) * cell_units + half, f64::from(cell.1) * cell_units + half);
        [x, y, map.heights.height_at(x, y)]
    };
    let last = cells[cells.len() - 1];
    let builders = builders_for(selection.selected(), &session.current, &map.blueprints, blueprint);
    if builders.is_empty() {
        feedback.show_rejected(Some(position_of(last)), "No selected unit can build that");
        return false;
    }
    let pending = pending_builds(&session.current);
    let valid: Vec<(u32, u32)> = cells
        .iter()
        .copied()
        .filter(|cell| placement_is_valid(&map.placement_map(), blueprint, *cell, &session.current.units, &pending))
        .collect();
    if valid.is_empty() {
        // Placement stays active, so that the player can try the next spot over.
        let reason = if would_be_shut_in(&map.placement_map(), blueprint, last) { "It would be too wide to leave there" } else { "Can't build there" };
        feedback.show_rejected(Some(position_of(last)), reason);
        return false;
    }
    // Only the first can replace existing orders, or each would cancel the one before it. The
    // whole selection goes, so that builders that cannot build it help those that can.
    let units = selection.selected().to_vec();
    for (index, &(cell_x, cell_y)) in valid.iter().enumerate() {
        feedback.add_marker(MarkerKind::Build, position_of((cell_x, cell_y)), None);
        // A unit being enhanced is queued it, so that the enhancement goes on.
        for order in spare_enhancing(session, vec![SimCommand::Build { units: units.clone(), blueprint, cell_x, cell_y, queued: queued || index > 0 }]).0 {
            session.send(order);
        }
    }
    let blocked = cells.len() - valid.len();
    let mut label = match valid.len() {
        1 => format!("Build: {}", unit.name),
        count => format!("Build: {count} x {}", unit.name),
    };
    if blocked > 0 {
        label.push_str(&format!(" ({blocked} blocked)"));
    }
    feedback.set_label(MarkerKind::Build, label);
    true
}

/// Where a template's structures fall under the cursor, for what the selection can build.
pub fn template_spots(snapshot: &SimSnapshot, selected: &[SimId], map: &MapInfo, ground: [f64; 2], template: &Template) -> Vec<Spot> {
    template.spots(&map.placement_map(), ground, &snapshot.units, &pending_builds(snapshot), &ui::builder_options(snapshot, selected, &map.blueprints))
}

/// Orders every structure of a template that can go where it falls, in its order, and shows what
/// happened. Returns whether anything was ordered.
pub fn place_template(session: &Session, selection: &Selection, camera: &Camera, map: &MapInfo, feedback: &mut OrderFeedback, template: &Template, queued: bool) -> bool {
    let Some(ground) = camera.screen_to_ground(selection.cursor(), &map.heights) else {
        return false;
    };
    let spots = template_spots(&session.current, selection.selected(), map, ground, template);
    let open: Vec<&Spot> = spots.iter().filter(|spot| spot.fit == Fit::Open).collect();
    let count = |fit: Fit| spots.iter().filter(|spot| spot.fit == fit).count();
    if open.is_empty() {
        let reason = if count(Fit::Blocked) > 0 {
            "Can't build there"
        } else if count(Fit::Beyond) > 0 {
            "No selected unit can build that"
        } else {
            "All of it is built or ordered there already"
        };
        feedback.show_rejected(ground_point(Some(ground), &map.heights), reason);
        return false;
    }
    let units = selection.selected().to_vec();
    for (index, spot) in open.iter().enumerate() {
        let half = f64::from(map.blueprints.get(spot.blueprint).footprint) * 0.5;
        let middle = [(f64::from(spot.cell.0) + half) * f64::from(TERRAIN_CELL_UNITS), (f64::from(spot.cell.1) + half) * f64::from(TERRAIN_CELL_UNITS)];
        feedback.add_marker(MarkerKind::Build, [middle[0], middle[1], map.heights.height_at(middle[0], middle[1])], None);
        // As in `place_structures`, only the first can replace what they were doing.
        let order = SimCommand::Build { units: units.clone(), blueprint: spot.blueprint, cell_x: spot.cell.0, cell_y: spot.cell.1, queued: queued || index > 0 };
        for order in spare_enhancing(session, vec![order]).0 {
            session.send(order);
        }
    }
    let mut label = format!("Template: {} buildings", open.len());
    for (fit, what) in [(Fit::Blocked, "blocked"), (Fit::Standing, "already there"), (Fit::Beyond, "they cannot build")] {
        if count(fit) > 0 {
            label.push_str(&format!(", {} {what}", count(fit)));
        }
    }
    feedback.set_label(MarkerKind::Build, label);
    true
}

/// A ground position with its height, for placing a marker.
pub fn ground_point(ground: Option<[f64; 2]>, heights: &HeightField) -> Option<[f64; 3]> {
    ground.map(|ground| [ground[0], ground[1], heights.height_at(ground[0], ground[1])])
}
