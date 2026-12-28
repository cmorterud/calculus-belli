//! The guide through a first match against the AI (`crate::sim::lessons::first_match`,
//! data/tutorial.toml, `--guide`, `?guide=on`): the tutorial's kind of steps in a panel over an
//! ordinary match, from the first extractor to the enemy commander. It can be put away, and gives
//! no orders.

use egui::{Align2, Color32, Pos2, Stroke, Vec2};

use crate::hud;
use crate::sim::blueprints::BlueprintId;
use crate::sim::components::Team;
use crate::sim::lessons::{self, fill, Goal};
use crate::sim::world::UnitView;
use crate::tutorial::{draw_ring, is_players, show_step, Look, Seen, View, Walk, RAW_PER_UNIT, PANEL_TOP, PANEL_WIDTH, QUICK_SELECT_CLEARANCE};

/// The enemy's start, on the ground and on the minimap.
const ENEMY_COLOR: Color32 = Color32::from_rgb(255, 104, 88);
/// The ring's radius round the enemy's start, in world units.
const ENEMY_RING: f64 = 260.0;
/// The same round the enemy commander, once it has been seen.
const COMMANDER_RING: f64 = 90.0;

/// The guide being followed in this match.
pub struct Guide {
    guide: lessons::Guide,
    walk: Walk,
    /// Where the enemy started, for the last step to mark.
    enemy_start: [f64; 2],
    hunt: Hunt,
    put_away: bool,
    /// The tick of the snapshot last seen: a lower one means the match restarted.
    last_tick: u32,
}

impl Guide {
    pub fn new(enemy_start: [f64; 2]) -> Self {
        Self { guide: lessons::first_match(), walk: Walk::default(), enemy_start, hunt: Hunt::default(), put_away: false, last_tick: 0 }
    }

    /// Goes on from this step, for a saved match.
    pub fn go_on_from(&mut self, step: usize) {
        self.walk = Walk::default();
        self.walk.step = step;
    }

    pub fn step_index(&self) -> usize {
        self.walk.step
    }

    /// Moves past the steps that are done, and draws the panel. Where the camera should look, if
    /// what a step is about is out of sight.
    pub fn show(&mut self, ctx: &egui::Context, view: &View) -> Option<Look> {
        if view.seen.snapshot.tick < self.last_tick {
            self.walk = Walk::default();
            self.hunt = Hunt::default();
        }
        self.last_tick = view.seen.snapshot.tick;
        self.walk.follow(&self.guide.step, view.seen);
        let step = self.guide.step.get(self.walk.step).filter(|_| view.seen.snapshot.match_result.is_none())?;
        if self.put_away {
            hud::panel(ctx, "guide tab", Align2::RIGHT_TOP, Vec2::new(-QUICK_SELECT_CLEARANCE, PANEL_TOP), |ui| {
                if ui.button("Show the guide").clicked() {
                    self.put_away = false;
                }
            });
            return None;
        }
        let look = self.walk.mark(ctx, step, view);
        if step.goal == Goal::Win {
            self.walk.hint = self.hunt.follow(&self.guide, self.enemy_start, view.seen);
            let (at, radius) = self.hunt.last_seen.map_or((self.enemy_start, ENEMY_RING), |at| (at, COMMANDER_RING));
            draw_ring(ctx, view, at, radius, ENEMY_COLOR);
            mark_minimap(ctx, view, at);
        }
        let mut skip = false;
        let (area, arrival) = hud::arriving_area(ctx, egui::Id::unique("guide"), Align2::RIGHT_TOP, Vec2::new(-QUICK_SELECT_CLEARANCE, PANEL_TOP));
        let panel = area.show(ctx, |ui| {
            arrival.fade(ui);
            egui::Frame::popup(ui.style()).inner_margin(12.0).show(ui, |ui| {
                ui.set_width(PANEL_WIDTH);
                ui.label(egui::RichText::new(&self.guide.title).size(hud::HEADING).strong().family(hud::strong_family()));
                ui.add_space(4.0);
                if self.walk.step == 0 {
                    ui.label(egui::RichText::new(&self.guide.intro).italics());
                    ui.add_space(6.0);
                }
                show_step(ui, step, &self.walk, self.guide.step.len(), view.seen.db);
                ui.horizontal(|ui| {
                    if step.goal != Goal::Win && ui.small_button("Skip step").clicked() {
                        skip = true;
                    }
                    if ui.small_button("Hide the guide").clicked() {
                        self.put_away = true;
                    }
                });
            });
        });
        crate::ui::note_side_panel(ctx, panel.response.rect.bottom());
        if skip {
            self.walk.advance();
        }
        look
    }
}

/// The last step: the player's army, to tell when an attack has cost them most of it, and where
/// they last saw the enemy commander.
#[derive(Default)]
struct Hunt {
    most: usize,
    lost: bool,
    last_seen: Option<[f64; 2]>,
}

impl Hunt {
    /// What the step adds to its text: what to do once an attack has failed, where the enemy
    /// commander is, or where to look for it once the army is there and it is not.
    fn follow(&mut self, guide: &lessons::Guide, enemy_start: [f64; 2], seen: &Seen) -> Option<String> {
        let blueprint = |unit: &UnitView| (unit.blueprint != u16::MAX).then(|| seen.db.get(BlueprintId(unit.blueprint)));
        let place = |unit: &UnitView| [f64::from(unit.x) / RAW_PER_UNIT, f64::from(unit.y) / RAW_PER_UNIT];
        let units = &seen.snapshot.units;
        let army: Vec<&UnitView> = units.iter().filter(|unit| is_players(unit) && unit.built_permille >= 1000 && blueprint(unit).is_some_and(|unit| unit.is_combat_unit() && !unit.is_commander())).collect();
        let commander = units.iter().find(|unit| unit.team != Team::Blue && !unit.remembered && blueprint(unit).is_some_and(|unit| unit.is_commander())).map(place);
        self.last_seen = commander.or(self.last_seen);
        let there = || army.iter().map(|unit| place(unit)).any(|[x, y]| (x - enemy_start[0]).hypot(y - enemy_start[1]) < ENEMY_RING);
        let text = if self.beaten(army.len()) {
            &guide.beaten
        } else if commander.is_some() {
            &guide.found
        } else if self.last_seen.is_some() {
            &guide.last_seen
        } else if there() {
            &guide.close_by
        } else {
            return None;
        };
        Some(fill(text, seen.db))
    }

    /// Whether the player's last attack was beaten back, with `now` units left. An army of a dozen
    /// is one to attack with again.
    fn beaten(&mut self, now: usize) -> bool {
        self.most = self.most.max(now);
        if self.lost && now >= 12 {
            (self.most, self.lost) = (now, false);
        }
        self.lost |= self.most >= 8 && now * 4 <= self.most;
        self.lost
    }
}

/// A pulsing circle on the minimap, over it as it last drew.
fn mark_minimap(ctx: &egui::Context, view: &View, at: [f64; 2]) {
    let Some(rect) = ctx.data(|data| data.get_temp::<egui::Rect>(egui::Id::unique(crate::minimap::MAP_RECT))) else {
        return;
    };
    let map_size = (view.heights.samples() - 1) as f64 * view.heights.cell_units();
    let share = at.map(|along| (along / map_size) as f32);
    let center = Pos2::new(rect.left() + share[0] * rect.width(), rect.bottom() - share[1] * rect.height());
    let pulse = (ctx.input(|input| input.time) * 3.0).sin().mul_add(0.15, 0.85) as f32;
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("guide minimap mark"))).with_clip_rect(rect);
    painter.circle_stroke(center, 11.0, Stroke::new(3.5_f32, Color32::from_black_alpha(140)));
    painter.circle_stroke(center, 10.0, Stroke::new(2.2_f32, ENEMY_COLOR.gamma_multiply(pulse)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_attack_is_beaten_once_most_of_the_army_is_gone() {
        let mut army = Hunt::default();
        assert!(!army.beaten(2), "an army still being built");
        assert!(!army.beaten(20));
        assert!(!army.beaten(9), "losses, but still a fight");
        assert!(army.beaten(5));
        assert!(army.beaten(11), "building the next one");
        assert!(!army.beaten(15), "ready to attack again");
        assert!(army.beaten(3), "beaten again");
    }
}
