//! The guide through a first match against the AI (`crate::sim::lessons::first_match`,
//! data/tutorial.toml, `--guide`, `?guide=on`): the tutorial's kind of steps in a panel over an
//! ordinary match, from the first extractor to the enemy commander. It can be put away, and gives
//! no orders.

use egui::{Align2, Color32, Pos2, Stroke, Vec2};

use crate::hud;
use crate::sim::lessons::{self, Goal};
use crate::tutorial::{draw_ring, show_step, Look, View, Walk, PANEL_TOP, PANEL_WIDTH, QUICK_SELECT_CLEARANCE};

/// The enemy's start, on the ground and on the minimap.
const ENEMY_COLOR: Color32 = Color32::from_rgb(255, 104, 88);
/// The ring's radius round the enemy's start, in world units.
const ENEMY_RING: f64 = 260.0;

/// The guide being followed in this match.
pub struct Guide {
    guide: lessons::Guide,
    walk: Walk,
    /// Where the enemy started, for the last step to mark.
    enemy_start: [f64; 2],
    put_away: bool,
    /// The tick of the snapshot last seen: a lower one means the match restarted.
    last_tick: u32,
}

impl Guide {
    pub fn new(enemy_start: [f64; 2]) -> Self {
        Self { guide: lessons::first_match(), walk: Walk::default(), enemy_start, put_away: false, last_tick: 0 }
    }

    pub fn step_index(&self) -> usize {
        self.walk.step
    }

    /// Moves past the steps that are done, and draws the panel. Where the camera should look, if
    /// what a step is about is out of sight.
    pub fn show(&mut self, ctx: &egui::Context, view: &View) -> Option<Look> {
        if view.seen.snapshot.tick < self.last_tick {
            self.walk = Walk::default();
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
            draw_ring(ctx, view, self.enemy_start, ENEMY_RING, ENEMY_COLOR);
            mark_minimap(ctx, view, self.enemy_start);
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
