//! The tutorial's interface: a panel that walks the player through a lesson's steps
//! (`crate::sim::lessons`, data/tutorial.toml), moving on as each is done, a ring on the ground
//! for steps that send units somewhere, and buttons to retry a lesson or move to the next.
//!
//! This is presentation code. It only reads what the player can see, the snapshot, the selection
//! and the camera, and gives no orders: the player plays every step.

use std::sync::Arc;

use egui::{Align2, Color32, Pos2, Rect, Stroke, Vec2};

use crate::hud;
use crate::render::camera::{Camera, HeightField};
use crate::sim::blueprints::{BlueprintDb, BlueprintId};
use crate::sim::components::{SimId, Team};
use crate::sim::lessons::{Goal, Lesson, Step};
use crate::sim::world::{MatchResult, SimSnapshot, UnitView};

/// How far the camera has to move, in world units, for a pan step.
pub const PAN_DISTANCE: f64 = 400.0;
/// How many times higher or lower the camera has to go for a zoom step.
pub const ZOOM_FACTOR: f64 = 1.6;
/// Raw `Fp` units in a world unit.
pub(crate) const RAW_PER_UNIT: f64 = 4096.0;
/// The ring's color: the green of a go-here marker.
const RING_COLOR: Color32 = Color32::from_rgb(120, 235, 140);
pub(crate) const PANEL_WIDTH: f32 = 360.0;
/// Where the panel starts, under the score panel.
pub(crate) const PANEL_TOP: f32 = 92.0;
/// Room left at the right of the screen for the quick select column of portraits.
pub(crate) const QUICK_SELECT_CLEARANCE: f32 = 66.0;

/// What the player sees this frame, which is everything a step is checked against.
pub struct Seen<'a> {
    pub snapshot: &'a SimSnapshot,
    pub selected: &'a [SimId],
    pub db: &'a BlueprintDb,
    /// The camera's focus on the ground, in world units, and its altitude.
    pub focus: [f64; 2],
    pub altitude: f64,
}

/// Where the camera was when a step began, for the pan and zoom steps.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct CameraStart {
    pub focus: [f64; 2],
    pub altitude: f64,
}

/// How far along a step is, for the panel: done, and a count to show if it has one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    pub done: bool,
    pub note: Option<String>,
    /// Whether one of what it waits for is being built.
    pub under_way: bool,
}

pub(crate) fn is_players(unit: &UnitView) -> bool {
    unit.team == Team::Blue && !unit.ally && !unit.remembered
}

fn of_unit(unit: &UnitView, wanted: Option<BlueprintId>) -> bool {
    wanted.is_none_or(|id| unit.blueprint == id.0)
}

/// How far along `step` is, from what the player sees. `start` is where the camera was when the
/// step began. A `next` step is never done here: the player presses Next.
pub fn progress(step: &Step, seen: &Seen, start: CameraStart) -> Progress {
    let wanted = step.unit.as_deref().and_then(|key| seen.db.find(key));
    let count = step.count() as usize;
    let counted = |have: usize, what: &str| Progress { done: have >= count, note: (count > 1).then(|| format!("{} of {count} {what}", have.min(count))), under_way: false };
    // One being built counts for how far along it is: the note says so while a step waits for it.
    let started = |id: BlueprintId| {
        let own = seen.snapshot.units.iter().filter(|unit| is_players(unit));
        own.filter_map(|unit| match unit.assembling {
            _ if unit.blueprint == id.0 && unit.built_permille < 1000 => Some(unit.built_permille),
            Some((item, permille, _)) if item == id.0 => Some(permille),
            _ => None,
        })
        .max()
    };
    match step.goal {
        Goal::Next => Progress { done: false, note: None, under_way: false },
        Goal::Pan => {
            let moved = (seen.focus[0] - start.focus[0]).hypot(seen.focus[1] - start.focus[1]);
            Progress { done: moved >= PAN_DISTANCE, note: None, under_way: false }
        }
        Goal::Zoom => {
            let ratio = seen.altitude / start.altitude.max(1.0);
            Progress { done: !(1.0 / ZOOM_FACTOR..=ZOOM_FACTOR).contains(&ratio), note: None, under_way: false }
        }
        Goal::Select => {
            let own = seen.snapshot.units.iter().filter(|unit| is_players(unit) && of_unit(unit, wanted));
            let (left, have) = own.fold((0, 0), |(left, have), unit| (left + 1, have + usize::from(seen.selected.contains(&unit.id))));
            // Some may have been lost since: all that are left will do.
            let count = count.min(left).max(1);
            Progress { done: have >= count, note: (count > 1).then(|| format!("{} of {count} selected", have.min(count))), under_way: false }
        }
        Goal::Reach => {
            let ([x, y], radius) = (step.at.unwrap_or_default(), f64::from(step.radius.unwrap_or_default()));
            let inside = |unit: &&UnitView| (f64::from(unit.x) / RAW_PER_UNIT - f64::from(x)).hypot(f64::from(unit.y) / RAW_PER_UNIT - f64::from(y)) <= radius;
            let have = seen.snapshot.units.iter().filter(|unit| is_players(unit) && !unit.is_structure && of_unit(unit, wanted)).filter(inside).count();
            counted(have, "in the ring")
        }
        Goal::Destroy => {
            let left = seen.snapshot.units.iter().filter(|unit| unit.team == Team::Red && !unit.remembered).count();
            // The first snapshots can come before the world has anything in it to see.
            let started = seen.snapshot.tick > 0;
            Progress { done: started && left == 0, note: (left > 0).then(|| format!("{left} enemies left")), under_way: false }
        }
        Goal::Have => {
            let have = seen.snapshot.units.iter().filter(|unit| is_players(unit) && of_unit(unit, wanted) && unit.built_permille >= 1000).count();
            let mut built = counted(have, "built");
            if let Some(permille) = wanted.filter(|_| !built.done).and_then(started) {
                let under_way = format!("building: {}%", permille / 10);
                built.under_way = true;
                built.note = Some(built.note.map_or_else(|| format!("B{}", &under_way[1..]), |note| format!("{note}, {under_way}")));
            }
            built
        }
        Goal::Win => Progress { done: seen.snapshot.match_result == Some(MatchResult::Winner(Team::Blue)), note: None, under_way: false },
    }
}

/// Whether the player has lost the lesson: their commander destroyed, or, where the lesson says,
/// every unit they had, with enemies still about.
pub fn failed(lesson: &Lesson, snapshot: &SimSnapshot) -> bool {
    if matches!(snapshot.match_result, Some(MatchResult::Winner(Team::Red) | MatchResult::Draw)) {
        return true;
    }
    if !lesson.fail_if_wiped || snapshot.tick == 0 {
        return false;
    }
    let players = snapshot.units.iter().filter(|unit| is_players(unit) && !unit.is_structure).count();
    let enemies = snapshot.units.iter().filter(|unit| unit.team == Team::Red && !unit.remembered).count();
    players == 0 && enemies > 0
}

/// The first lesson not in `finished`, by id: none once all are, to start over from the first.
pub fn next_lesson(finished: &[String]) -> Option<String> {
    crate::sim::lessons::all().into_iter().map(|lesson| lesson.id).find(|id| !finished.contains(id))
}

/// What the panel asks the game to do.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum TutorialAction {
    /// Start the lesson at this position from the beginning.
    Start(usize),
    /// Move the camera to look at a place, so that it shows clear of the panels.
    Look(Look),
    /// Leave the tutorial for a first match against the Beginner AI, with its guide.
    FirstMatch,
}

/// Where the camera should look, and where on screen that should show.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Look {
    pub at: [f64; 2],
    /// 0 keeps the camera's own.
    pub altitude: f64,
    /// The middle of the part of the screen that is clear of panels, in pixels, and half its width.
    pub screen: [f64; 2],
    pub half_width: f64,
    /// How much ground has to fit across that part, in world units: the camera goes higher for it.
    pub across: f64,
}

/// What a panel needs of the frame it draws on.
pub struct View<'a> {
    pub seen: &'a Seen<'a>,
    pub camera: &'a Camera,
    pub heights: &'a HeightField,
    pub pixels_per_point: f32,
}

/// The part of the screen, in points, that the minimap, the panels at the top and bottom and a
/// step's own panel at the right leave clear.
fn clear_area(ctx: &egui::Context) -> Rect {
    let screen = ctx.content_rect();
    let left = ctx.data(|data| data.get_temp::<Rect>(egui::Id::unique(crate::minimap::MAP_RECT))).map_or(0.0, |map| map.right() + 12.0);
    let right = screen.right() - QUICK_SELECT_CLEARANCE - PANEL_WIDTH - 40.0;
    Rect::from_min_max(Pos2::new(left, screen.top() + PANEL_TOP), Pos2::new(right.max(left + 80.0), screen.bottom() - crate::ui::COMMAND_BAR_HEIGHT - 12.0))
}

/// The steps of a lesson or guide being followed: which one, and how it stands.
#[derive(Default)]
pub(crate) struct Walk {
    pub step: usize,
    pub note: Option<String>,
    under_way: bool,
    camera_start: Option<CameraStart>,
    /// What has to be selected first, if a step to build something finds nothing selected that can.
    pub(crate) hint: Option<String>,
    /// Whether what the step is about has been brought into view.
    looked: bool,
}

impl Walk {
    pub fn advance(&mut self) {
        *self = Self { step: self.step + 1, ..Self::default() };
    }

    /// Moves past every step that is done. Steps done at once, such as a selection already made,
    /// all pass in one frame.
    pub fn follow(&mut self, steps: &[Step], seen: &Seen) {
        while let Some(step) = steps.get(self.step) {
            let start = *self.camera_start.get_or_insert(CameraStart { focus: seen.focus, altitude: seen.altitude });
            let progress = progress(step, seen, start);
            if !progress.done {
                (self.note, self.under_way) = (progress.note, progress.under_way);
                return;
            }
            self.advance();
        }
    }

    /// Marks what the current step is about: the units to select, the place to go, and the build
    /// button to press. Where to look, once a step, if that is out of sight.
    pub fn mark(&mut self, ctx: &egui::Context, step: &Step, view: &View) -> Option<Look> {
        let wanted = step.unit.as_deref().and_then(|key| view.seen.db.find(key));
        let mut places: Vec<[f64; 2]> = Vec::new();
        match step.goal {
            Goal::Select => {
                for unit in view.seen.snapshot.units.iter().filter(|unit| is_players(unit) && of_unit(unit, wanted)) {
                    let at = [f64::from(unit.x) / RAW_PER_UNIT, f64::from(unit.y) / RAW_PER_UNIT];
                    places.push(at);
                    if !view.seen.selected.contains(&unit.id) {
                        draw_ring(ctx, view, at, f64::from(unit.radius) / RAW_PER_UNIT * 1.8, RING_COLOR);
                    }
                }
            }
            Goal::Reach => {
                if let (Some([x, y]), Some(radius)) = (step.at, step.radius) {
                    places.push([f64::from(x), f64::from(y)]);
                    draw_ring(ctx, view, [f64::from(x), f64::from(y)], f64::from(radius), RING_COLOR);
                }
            }
            Goal::Have => {
                crate::ui::point_at_build_button(ctx, wanted);
                self.hint = wanted.filter(|_| !self.under_way).and_then(|item| point_at_builder(ctx, item, view));
            }
            Goal::Next | Goal::Pan | Goal::Zoom | Goal::Destroy | Goal::Win => {}
        }
        if places.is_empty() || std::mem::replace(&mut self.looked, true) {
            return None;
        }
        let middle = [0, 1].map(|axis| places.iter().map(|at| at[axis]).sum::<f64>() / places.len() as f64);
        let clear = clear_area(ctx);
        let in_view = view.camera.world_to_screen([middle[0], middle[1], view.heights.height_at(middle[0], middle[1])]).is_some_and(|[x, y]| clear.contains(Pos2::new(x as f32 / view.pixels_per_point, y as f32 / view.pixels_per_point)));
        (!in_view).then(|| look_clear_of_panels(ctx, middle, 0.0, 0.0, view.pixels_per_point))
    }
}

/// Rings what can build `item`, where nothing selected can, as the step's keys do nothing until
/// it is selected. Says so.
fn point_at_builder(ctx: &egui::Context, item: BlueprintId, view: &View) -> Option<String> {
    let seen = view.seen;
    let can = |unit: &&UnitView| is_players(unit) && unit.built_permille >= 1000 && unit.blueprint != u16::MAX && seen.db.can_build(BlueprintId(unit.blueprint), item, unit.faction);
    let builders: Vec<&UnitView> = seen.snapshot.units.iter().filter(can).collect();
    if builders.iter().any(|unit| seen.selected.contains(&unit.id)) {
        return None;
    }
    for unit in &builders {
        draw_ring(ctx, view, [f64::from(unit.x) / RAW_PER_UNIT, f64::from(unit.y) / RAW_PER_UNIT], f64::from(unit.radius) / RAW_PER_UNIT * 1.8, RING_COLOR);
    }
    let name = &seen.db.get(BlueprintId(builders.first()?.blueprint)).name;
    Some(format!("First click your {name} to select it."))
}

fn look_clear_of_panels(ctx: &egui::Context, at: [f64; 2], altitude: f64, across: f64, pixels_per_point: f32) -> Look {
    let clear = clear_area(ctx);
    let pixels = |points: f32| f64::from(points * pixels_per_point);
    Look { at, altitude, screen: [pixels(clear.center().x), pixels(clear.center().y)], half_width: pixels(clear.width() / 2.0), across }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum State {
    Playing,
    Done,
    Failed,
}

/// The tutorial under way: which lesson, which step, and how it stands.
pub struct Tutorial {
    lessons: Vec<Arc<Lesson>>,
    lesson: usize,
    walk: Walk,
    state: State,
    /// Whether the camera has been set over the lesson, which waits for the panels to be laid out.
    framed: bool,
    /// The lessons finished before, by id.
    finished: Vec<String>,
    /// The tick of the snapshot the lesson last saw: a lower one means the match restarted.
    last_tick: u32,
}

impl Tutorial {
    /// The tutorial, starting at the lesson at `lesson`, for someone who has finished `finished`.
    pub fn new(lessons: Vec<Lesson>, lesson: usize, finished: Vec<String>) -> Self {
        let lessons: Vec<Arc<Lesson>> = lessons.into_iter().map(Arc::new).collect();
        let lesson = lesson.min(lessons.len().saturating_sub(1));
        Self { lessons, lesson, walk: Walk::default(), state: State::Playing, framed: false, finished, last_tick: 0 }
    }

    /// The lesson being played, to build its match.
    pub fn lesson(&self) -> Arc<Lesson> {
        Arc::clone(&self.lessons[self.lesson])
    }

    pub fn lesson_index(&self) -> usize {
        self.lesson
    }

    pub fn step_index(&self) -> usize {
        self.walk.step
    }

    pub fn lesson_count(&self) -> usize {
        self.lessons.len()
    }

    /// Whether the lesson's last step is done.
    pub fn lesson_done(&self) -> bool {
        self.state == State::Done
    }

    /// The lessons finished, before now or since, by id.
    pub fn finished(&self) -> &[String] {
        &self.finished
    }

    /// Whether the lesson's clock should stand still, for a step that is read first.
    pub fn holds_clock(&self) -> bool {
        self.state == State::Playing && self.current_step().is_some_and(|step| step.hold)
    }

    /// Moves to the lesson at `index`, from its first step. The game restarts the match with it.
    pub fn start(&mut self, index: usize) {
        self.lesson = index.min(self.lessons.len() - 1);
        self.walk = Walk::default();
        self.state = State::Playing;
        self.framed = false;
        self.last_tick = 0;
    }

    fn current_step(&self) -> Option<&Step> {
        self.lessons[self.lesson].step.get(self.walk.step)
    }

    fn finish_if_done(&mut self) {
        let lesson = &self.lessons[self.lesson];
        if self.state == State::Playing && self.walk.step >= lesson.step.len() {
            self.state = State::Done;
            if !self.finished.contains(&lesson.id) {
                self.finished.push(lesson.id.clone());
            }
        }
    }

    /// Checks the current step against what the player sees, and moves on if it is done.
    pub fn update(&mut self, seen: &Seen) {
        if seen.snapshot.tick < self.last_tick {
            // The match restarted under the lesson, as Play again does.
            self.start(self.lesson);
        }
        self.last_tick = seen.snapshot.tick;
        if self.state != State::Playing {
            return;
        }
        if failed(&self.lessons[self.lesson], seen.snapshot) {
            self.state = State::Failed;
            return;
        }
        let lesson = Arc::clone(&self.lessons[self.lesson]);
        self.walk.follow(&lesson.step, seen);
        self.finish_if_done();
    }

    /// Where the camera goes as the lesson starts, so that its ground shows between the panels.
    fn frame(&self, ctx: &egui::Context, pixels_per_point: f32) -> Option<Look> {
        let [x, y, altitude] = self.lessons[self.lesson].camera?;
        Some(look_clear_of_panels(ctx, [f64::from(x), f64::from(y)], f64::from(altitude), f64::from(self.lessons[self.lesson].across), pixels_per_point))
    }

    /// Draws the panel and marks what the current step is about, and handles Next. Asks for a
    /// lesson to start, and for the camera to move, through `actions`.
    pub fn show(&mut self, ctx: &egui::Context, view: &View, actions: &mut Vec<TutorialAction>) {
        let db = view.seen.db;
        let lesson = Arc::clone(&self.lessons[self.lesson]);
        // The first frame lays the minimap out, and the camera is set from the next.
        if !self.framed && ctx.data(|data| data.get_temp::<Rect>(egui::Id::unique(crate::minimap::MAP_RECT))).is_some() {
            self.framed = true;
            actions.extend(self.frame(ctx, view.pixels_per_point).map(TutorialAction::Look));
        } else if let Some(step) = lesson.step.get(self.walk.step).filter(|_| self.framed && self.state == State::Playing) {
            actions.extend(self.walk.mark(ctx, step, view).map(TutorialAction::Look));
        }
        let mut next = false;
        // On the right, under the score panel and left of the quick select column.
        let (area, arrival) = hud::arriving_area(ctx, egui::Id::unique("tutorial"), Align2::RIGHT_TOP, Vec2::new(-QUICK_SELECT_CLEARANCE, PANEL_TOP));
        let panel = area.show(ctx, |ui| {
            arrival.fade(ui);
            egui::Frame::popup(ui.style()).inner_margin(12.0).show(ui, |ui| {
                ui.set_width(PANEL_WIDTH);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("Lesson {} of {}", self.lesson + 1, self.lessons.len())).size(hud::SMALL).weak());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.menu_button("Lessons", |ui| {
                            for (index, other) in self.lessons.iter().enumerate() {
                                if ui.selectable_label(index == self.lesson, format!("{}. {}{}", index + 1, other.title, if self.finished.contains(&other.id) { " (done)" } else { "" })).clicked() {
                                    actions.push(TutorialAction::Start(index));
                                    ui.close();
                                }
                            }
                        });
                    });
                });
                ui.label(egui::RichText::new(&lesson.title).size(hud::HEADING).strong().family(hud::strong_family()));
                ui.add_space(4.0);
                match self.state {
                    State::Playing => {
                        if self.walk.step == 0 {
                            ui.label(egui::RichText::new(crate::sim::lessons::fill(&lesson.intro, db)).italics());
                            ui.add_space(6.0);
                        }
                        let Some(step) = self.current_step() else {
                            return;
                        };
                        show_step(ui, step, &self.walk, lesson.step.len(), db);
                        ui.horizontal(|ui| {
                            if step.goal == Goal::Next {
                                next = hud::main_button(ui, "Next").clicked();
                            } else if ui.small_button("Skip step").clicked() {
                                next = true;
                            }
                            if ui.small_button("Restart lesson").clicked() {
                                actions.push(TutorialAction::Start(self.lesson));
                            }
                        });
                    }
                    State::Done => {
                        ui.label(egui::RichText::new("Lesson complete").color(RING_COLOR).strong().family(hud::strong_family()));
                        ui.label(crate::sim::lessons::fill(&lesson.outro, db));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            match self.lessons.get(self.lesson + 1) {
                                Some(following) => {
                                    if hud::main_button(ui, format!("Next lesson: {}", following.title)).clicked() {
                                        actions.push(TutorialAction::Start(self.lesson + 1));
                                    }
                                }
                                None => {
                                    if hud::main_button(ui, "Play your first match").clicked() {
                                        actions.push(TutorialAction::FirstMatch);
                                    }
                                }
                            }
                            if ui.small_button("Play it again").clicked() {
                                actions.push(TutorialAction::Start(self.lesson));
                            }
                        });
                    }
                    State::Failed => {
                        ui.label(egui::RichText::new("Not this time").color(Color32::from_rgb(255, 140, 120)).strong().family(hud::strong_family()));
                        ui.label("Your units were destroyed. Have another go: the hints in the last step say how to win it.");
                        ui.add_space(6.0);
                        if hud::main_button(ui, "Try again").clicked() {
                            actions.push(TutorialAction::Start(self.lesson));
                        }
                    }
                }
            });
        });
        crate::ui::note_side_panel(ctx, panel.response.rect.bottom());
        if next {
            self.walk.advance();
            self.finish_if_done();
        }
    }
}

/// A step's place in the list, its text, and how far along it is.
pub(crate) fn show_step(ui: &mut egui::Ui, step: &Step, walk: &Walk, steps: usize, db: &BlueprintDb) {
    ui.label(egui::RichText::new(format!("Step {} of {steps}", walk.step + 1)).size(hud::SMALL).weak());
    ui.label(crate::ui::bold_keys(&crate::input::hotkeys::relabel(&step.text(db))));
    for line in walk.note.iter().chain(&walk.hint) {
        ui.add_space(2.0);
        ui.label(egui::RichText::new(line).color(RING_COLOR));
    }
    ui.add_space(6.0);
}

/// A pulsing ring on the ground, round where a step sends units or what it is about.
pub(crate) fn draw_ring(ctx: &egui::Context, view: &View, at: [f64; 2], radius: f64, color: Color32) {
    let (camera, heights, pixels_per_point) = (view.camera, view.heights, view.pixels_per_point);
    const SEGMENTS: usize = 72;
    let painter = ctx.layer_painter(egui::LayerId::background());
    let [x, y] = at;
    let pulse = (ctx.input(|input| input.time) * 3.0).sin().mul_add(0.25, 0.75) as f32;
    ctx.request_repaint();
    let points: Vec<Option<Pos2>> = (0..=SEGMENTS)
        .map(|index| {
            let angle = index as f64 / SEGMENTS as f64 * std::f64::consts::TAU;
            let (px, py) = (x + radius * angle.cos(), y + radius * angle.sin());
            camera.world_to_screen([px, py, heights.height_at(px, py)]).map(|pixels| Pos2::new(pixels[0] as f32 / pixels_per_point, pixels[1] as f32 / pixels_per_point))
        })
        .collect();
    // A faint fill, so that the ring reads as a place even zoomed far out.
    if points.iter().all(Option::is_some) {
        let outline: Vec<Pos2> = points.iter().flatten().copied().collect();
        painter.add(egui::Shape::convex_polygon(outline, color.gamma_multiply(0.12 * pulse), Stroke::NONE));
    }
    for pair in points.windows(2) {
        if let [Some(from), Some(to)] = pair {
            painter.line_segment([*from, *to], Stroke::new(5.0_f32, Color32::from_black_alpha(90)));
            painter.line_segment([*from, *to], Stroke::new(2.5_f32, color.gamma_multiply(pulse)));
        }
    }
    if let Some(center) = camera.world_to_screen([x, y, heights.height_at(x, y)]) {
        let center = Pos2::new(center[0] as f32 / pixels_per_point, center[1] as f32 / pixels_per_point);
        painter.circle_filled(center, 4.0, color.gamma_multiply(pulse));
    }
}
