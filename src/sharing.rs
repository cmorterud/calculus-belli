//! Sharing with allies, in a team match: the panel that sends them materiel and energy and gives
//! them the selected units, opened with Ctrl+G or the button at the top. What it asks for goes to
//! the simulation as commands (`SimCommand::SendResources`, `SimCommand::GiveUnits`); what came of
//! it comes back as gifts in the snapshots, which `crate::alerts` tells both players of.

use egui::{Align2, Color32, Pos2, Rect, RichText, Stroke, Vec2};

use crate::hud;
use crate::player_colors::Palette;
use crate::sim::blueprints::{BlueprintDb, BlueprintId};
use crate::sim::commands::SimCommand;
use crate::sim::components::{PlayerId, SimId, Team};
use crate::sim::world::{SimSnapshot, Stores};
use crate::ui::UiAction;

/// How long the button to give units waits for its second click, in seconds.
const ASK_SECONDS: f64 = 6.0;
/// The shares of the player's own store that the buttons send, in percent, and what they say.
const SHARES: [(i64, &str); 3] = [(25, "25%"), (50, "50%"), (100, "All")];

const NAME_WIDTH: f32 = 104.0;
const METER_WIDTH: f32 = 76.0;
const SHARE_BUTTON: Vec2 = Vec2::new(34.0, 22.0);
const GIVE_BUTTON: Vec2 = Vec2::new(92.0, 22.0);
/// An ally's row, from the color to the end of the last button.
const ROW_WIDTH: f32 = 623.0;
/// The room the selection's panel takes at the left, with the gaps round it and this one's edges.
const SELECTION_WIDTH: f32 = 372.0;
const SELECTION_HEIGHT: f32 = 100.0;

/// Whether the panel is open, and the units it has asked about giving, to whom, and when.
#[derive(Clone, Debug, Default)]
pub struct Sharing {
    pub open: bool,
    asked: Option<(PlayerId, Vec<SimId>, f64)>,
}

/// Which of a match's players the person is: online, the one in their seat, and otherwise their
/// team's first.
pub fn person(snapshot: &SimSnapshot, team: Team, seat: Option<PlayerId>) -> Option<PlayerId> {
    seat.filter(|seat| seat.index() < snapshot.players.len()).or_else(|| snapshot.players.iter().position(|player| player.team == team).map(|index| PlayerId(index as u8)))
}

/// The allies the person can share with: everyone else on their team who is still in the match,
/// while it goes on.
pub fn allies(snapshot: &SimSnapshot, me: PlayerId) -> Vec<PlayerId> {
    let Some(mine) = snapshot.players.get(me.index()).filter(|player| !player.out && snapshot.match_result.is_none()) else {
        return Vec::new();
    };
    snapshot.players.iter().enumerate().filter(|(index, player)| *index != me.index() && player.team == mine.team && !player.out).map(|(index, _)| PlayerId(index as u8)).collect()
}

/// What an ally is called: online by name, and against the AI as the score panel has them.
pub fn ally_name(snapshot: &SimSnapshot, player: PlayerId, names: &[String]) -> String {
    names.get(player.index()).cloned().unwrap_or_else(|| {
        let team = snapshot.players.get(player.index()).map(|player| player.team);
        let place = snapshot.players.iter().take(player.index()).filter(|other| Some(other.team) == team).count();
        format!("Ally {} (AI)", place + 1)
    })
}

/// Those of the selected units that can be given away: the person's own, finished, and no
/// commander, as `SimWorld::can_be_given` has it.
pub fn giveable(snapshot: &SimSnapshot, selected: &[SimId], team: Team, db: &BlueprintDb) -> Vec<SimId> {
    selected
        .iter()
        .copied()
        .filter(|id| {
            snapshot.units.binary_search_by_key(id, |unit| unit.id).is_ok_and(|index| {
                let unit = &snapshot.units[index];
                crate::input::selection::own(unit, team) && !unit.remembered && unit.built_permille == 1000 && unit.blueprint != u16::MAX && !db.get(BlueprintId(unit.blueprint)).is_commander()
            })
        })
        .collect()
}

/// How much `percent` of what is stored comes to, in whole units, once it is cut to the room there
/// is for it.
pub fn share_of(stored: i64, percent: i64, room: i64) -> u32 {
    u32::try_from((stored * percent / 100).min(room).max(0)).unwrap_or(u32::MAX)
}

/// "3 units", for a line.
fn units(count: usize) -> String {
    if count == 1 { "1 unit".to_string() } else { format!("{count} units") }
}

impl Sharing {
    /// Shows the panel, if it is open and there is anyone to share with. `me` is the person, and
    /// `names` what an online match's players are called.
    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, ctx: &egui::Context, snapshot: &SimSnapshot, selected: &[SimId], db: &BlueprintDb, me: PlayerId, names: &[String], actions: &mut Vec<UiAction>) {
        let allies = allies(snapshot, me);
        if allies.is_empty() {
            self.open = false;
        }
        if !self.open {
            self.asked = None;
            return;
        }
        let team = snapshot.players[me.index()].team;
        let giving = giveable(snapshot, selected, team, db);
        let now = ctx.input(|input| input.time);
        // The question goes away with its time, or once other units are selected.
        self.asked = self.asked.take().filter(|(_, asked, at)| *asked == giving && now - at < ASK_SECONDS);
        let palette = Palette::of(ctx);
        // Over the right end of the command bar, clear of the hints and warnings at the top of the
        // screen and of the selection's panel at the left, or above that where there is no room
        // beside it.
        let above = if ctx.content_rect().width() < ROW_WIDTH + SELECTION_WIDTH { SELECTION_HEIGHT } else { 0.0 };
        hud::panel(ctx, "sharing", Align2::RIGHT_BOTTOM, Vec2::new(-4.0, -(crate::ui::COMMAND_BAR_HEIGHT + 2.0 + above)), |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Share with allies").size(hud::BODY).strong().family(hud::strong_family()));
                let hint = if giving.is_empty() { "Select units or buildings to give them".to_string() } else { format!("{} selected to give", units(giving.len())) };
                ui.label(RichText::new(hint).size(hud::SMALL).color(hud::DIM_TEXT));
                // At the far end, over the end of the rows.
                let left = (ROW_WIDTH - (ui.min_rect().width() + 5.0)).max(0.0);
                ui.allocate_ui_with_layout(Vec2::new(left, 18.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").on_hover_text("[Ctrl+G]").clicked() {
                        self.open = false;
                    }
                });
            });
            for ally in allies {
                let name = ally_name(snapshot, ally, names);
                ui.horizontal(|ui| {
                    ally_label(ui, &name, palette.player(team, ally).ui);
                    if let Some(theirs) = snapshot.players[ally.index()].stores {
                        for energy in [false, true] {
                            share_buttons(ui, snapshot, (me, ally), &name, &theirs, energy, actions);
                        }
                    }
                    self.give_button(ui, ally, &name, &giving, now, actions);
                });
            }
        });
    }

    /// The button that gives an ally the selected units, on its second click: there is no taking
    /// them back.
    fn give_button(&mut self, ui: &mut egui::Ui, ally: PlayerId, name: &str, giving: &[SimId], now: f64, actions: &mut Vec<UiAction>) {
        let asking = self.asked.as_ref().is_some_and(|(asked, _, _)| *asked == ally);
        let text = match giving.len() {
            0 => "Give units".to_string(),
            _ if asking => "Click to confirm".to_string(),
            count => format!("Give {}", units(count)),
        };
        let mut button = egui::Button::new(RichText::new(text).size(hud::SMALL).color(if asking { Color32::from_rgb(20, 18, 12) } else { hud::TEXT })).min_size(GIVE_BUTTON);
        if asking {
            button = button.fill(hud::GLOW);
        }
        let response = ui.add_enabled(!giving.is_empty(), button);
        let response = response.on_hover_text(format!("{name} gets them for good, as they are, with what they carry. Buildings go on with their work at {name}'s cost.")).on_disabled_hover_text("Select units or finished buildings first. Commanders cannot be given.");
        if response.clicked() {
            if asking {
                self.asked = None;
                actions.push(UiAction::Share(SimCommand::GiveUnits { units: giving.to_vec(), to: ally }));
            } else {
                self.asked = Some((ally, giving.to_vec(), now));
            }
        }
    }
}

/// An ally's color and name, cut short to its column.
fn ally_label(ui: &mut egui::Ui, name: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(NAME_WIDTH, SHARE_BUTTON.y), egui::Sense::hover());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect(Rect::from_center_size(Pos2::new(rect.left() + 5.0, rect.center().y), Vec2::splat(8.0)), 1.0, color, Stroke::new(1.0_f32, Color32::from_black_alpha(160)), egui::StrokeKind::Middle);
    painter.text(Pos2::new(rect.left() + 14.0, rect.center().y), Align2::LEFT_CENTER, name, hud::strong(hud::BODY), hud::TEXT);
}

/// How full an ally's store of one resource is, and the buttons that send them some of the
/// player's own.
fn share_buttons(ui: &mut egui::Ui, snapshot: &SimSnapshot, (me, ally): (PlayerId, PlayerId), name: &str, theirs: &Stores, energy: bool, actions: &mut Vec<UiAction>) {
    let mine = &snapshot.economy;
    let (what, stored, held, capacity) = if energy { ("energy", mine.energy, theirs.energy, theirs.energy_capacity) } else { ("materiel", mine.mass, theirs.mass, theirs.mass_capacity) };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(METER_WIDTH + 18.0, SHARE_BUTTON.y), egui::Sense::hover());
    let painter = ui.painter();
    hud::resource_mark(painter, Pos2::new(rect.left() + 8.0, rect.center().y), 6.5, energy);
    let bar = Rect::from_min_size(Pos2::new(rect.left() + 18.0, rect.top() + 3.0), Vec2::new(METER_WIDTH, 5.0));
    hud::meter(painter, bar, if capacity > 0 { held as f32 / capacity as f32 } else { 0.0 }, if energy { hud::ENERGY } else { hud::MASS });
    painter.text(Pos2::new(bar.left(), rect.bottom()), Align2::LEFT_BOTTOM, format!("{} / {}", hud::compact(held), hud::compact(capacity)), hud::regular(hud::SMALL), hud::DIM_TEXT);
    response.on_hover_text(format!("{name} has {held} {what} stored, of {capacity} at most."));
    ui.spacing_mut().item_spacing.x = 2.0;
    for (percent, label) in SHARES {
        let amount = share_of(stored, percent, capacity - held);
        let why = if capacity <= held { format!("{name} has no room for more {what}.") } else { format!("You have no {what} stored.") };
        let hint = if i64::from(amount) < stored * percent / 100 { format!("Send {name} {amount} {what}: all they have room for.") } else { format!("Send {name} {amount} {what}, {percent}% of yours.") };
        let button = egui::Button::new(RichText::new(label).size(hud::SMALL)).min_size(SHARE_BUTTON);
        if ui.add_enabled(amount > 0, button).on_hover_text(hint).on_disabled_hover_text(why).clicked() {
            let (mass, energy) = if energy { (0, amount) } else { (amount, 0) };
            actions.push(UiAction::Share(SimCommand::SendResources { from: me, to: ally, mass, energy }));
        }
    }
    ui.spacing_mut().item_spacing.x = 5.0;
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::world::PlayerView;

    fn player(team: Team, out: bool) -> PlayerView {
        PlayerView { team, out, units: 0, army: 0, mass_income: None, stores: Some(Stores { mass: 100, mass_capacity: 1_000, energy: 4_000, energy_capacity: 4_000 }), start: None }
    }

    fn match_of(players: Vec<PlayerView>) -> SimSnapshot {
        let economy = crate::sim::world::EconomyView { mass: 800, mass_capacity: 1_000, energy: 2_000, energy_capacity: 4_000, ..Default::default() };
        SimSnapshot { players, economy, ..SimSnapshot::default() }
    }

    #[test]
    fn only_living_allies_are_there_to_share_with() {
        let snapshot = match_of(vec![player(Team::Blue, false), player(Team::Blue, true), player(Team::Blue, false), player(Team::Red, false)]);
        assert_eq!(person(&snapshot, Team::Blue, None), Some(PlayerId(0)));
        assert_eq!(person(&snapshot, Team::Blue, Some(PlayerId(2))), Some(PlayerId(2)));
        assert_eq!(allies(&snapshot, PlayerId(0)), [PlayerId(2)]);
        assert!(allies(&snapshot, PlayerId(1)).is_empty(), "nor has a player who is out anyone");
        assert!(allies(&snapshot, PlayerId(3)).is_empty());
        assert_eq!(ally_name(&snapshot, PlayerId(2), &[]), "Ally 3 (AI)");
        assert_eq!(ally_name(&snapshot, PlayerId(2), &["You".into(), "Bo".into(), "Ada".into()]), "Ada");
    }

    #[test]
    fn a_share_is_cut_to_the_room_for_it() {
        assert_eq!(share_of(800, 25, 10_000), 200);
        assert_eq!(share_of(800, 100, 300), 300);
        assert_eq!(share_of(0, 100, 300), 0);
        assert_eq!(share_of(800, 100, -5), 0, "a store past its room takes nothing");
    }

    /// Draws the panel once with a click where the button that says `label` was, and gives what it
    /// asked for.
    fn click(ctx: &egui::Context, sharing: &mut Sharing, snapshot: &SimSnapshot, selected: &[SimId], label: &str, time: f64) -> Vec<UiAction> {
        let db = BlueprintDb::shared();
        let mut frame = |events: Vec<egui::Event>, time: f64| {
            let mut actions = Vec::new();
            let input = egui::RawInput { events, time: Some(time), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1_280.0, 720.0))), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| sharing.show(ui.ctx(), snapshot, selected, &db, PlayerId(0), &[], &mut actions));
            output.textures_delta.clear();
            (actions, output)
        };
        // Twice first, for the panel to find its size.
        frame(Vec::new(), time);
        frame(Vec::new(), time + 0.3);
        let (_, output) = frame(Vec::new(), time + 0.6);
        let at = output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == label => Some(text.pos + text.galley.rect.center().to_vec2()),
            _ => None,
        });
        let pos = at.unwrap_or_else(|| panic!("no button says {label}"));
        let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        frame(vec![egui::Event::PointerMoved(pos)], time + 0.65);
        frame(vec![button(true)], time + 0.7);
        frame(vec![button(false)], time + 0.75).0
    }

    #[test]
    fn the_panel_sends_and_gives_on_a_second_click() {
        let ctx = egui::Context::default();
        crate::ui::install_fonts(&ctx);
        let db = BlueprintDb::shared();
        let mut snapshot = match_of(vec![player(Team::Blue, false), player(Team::Blue, false), player(Team::Red, false)]);
        let mut world = crate::sim::world::SimWorld::new(crate::sim::config::SimConfig { map_units: 5_120, terrain: crate::sim::config::TerrainStyle::Flat, fog_of_war: false, ..Default::default() }, 1);
        for (key, x) in [("command_rig", 1_000), ("t1_medium_tank", 1_200)] {
            world.spawn_mobile(db.id(key), Team::Blue, crate::math::fp::Vec2Fp::new(crate::math::fp::fp_int(x), crate::math::fp::fp_int(1_000)));
        }
        snapshot.units = world.snapshot_for(Some(Team::Blue)).units;
        let selected: Vec<SimId> = snapshot.units.iter().map(|unit| unit.id).collect();
        let mut sharing = Sharing { open: true, asked: None };
        // The first "All" is materiel's: 800, all of which fits.
        let sent = click(&ctx, &mut sharing, &snapshot, &selected, "All", 1.0);
        assert!(matches!(sent.as_slice(), [UiAction::Share(SimCommand::SendResources { from: PlayerId(0), to: PlayerId(1), mass: 800, energy: 0 })]), "{sent:?}");
        // The commander stays out of what is given, which takes two clicks.
        assert!(click(&ctx, &mut sharing, &snapshot, &selected, "Give 1 unit", 5.0).is_empty());
        let given = click(&ctx, &mut sharing, &snapshot, &selected, "Click to confirm", 6.0);
        assert!(matches!(given.as_slice(), [UiAction::Share(SimCommand::GiveUnits { units, to: PlayerId(1) })] if *units == selected[1..]), "{given:?}");
        // Asked, and left: the question goes.
        click(&ctx, &mut sharing, &snapshot, &selected, "Give 1 unit", 10.0);
        assert!(click(&ctx, &mut sharing, &snapshot, &selected, "Give 1 unit", 20.0).is_empty());
    }
}
