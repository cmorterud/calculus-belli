//! Chat and map pings between the players of an online match: the lines under the minimap, the
//! box to type in, and the marks on the ground and the minimap. Presentation only: what players
//! say goes through the relay beside the match (`crate::net::talk`), and never touches the
//! simulation.
//!
//! In a team match, pings go to the player's team, and so does chat unless they choose everyone.
//! In a 1v1 both go to the opponent, who is the only one there to hear.
//!
//! Opponents from Quick Match are strangers: nothing they type shows, and nothing can be typed to
//! them, unless the player turns that on. Pings hold no words of theirs, so those always work.
#![allow(clippy::disallowed_types)]

use egui::{Align2, Color32, Pos2, Stroke, Vec2};

use crate::hud;
use crate::minimap;
use crate::net::lockstep::OnlineStatus;
use crate::net::protocol::{MarkKind, MAX_CHAT_CHARS};
use crate::net::talk::{Heard, Said, Talk};
use crate::player_colors::Palette;
use crate::render::camera::{Camera, HeightField};
use crate::settings::ChatFrom;
use crate::sim::components::{PlayerId, Team};
use crate::ui::UiAction;

/// How long a line shows with the box closed, in seconds; the last second it fades.
const LINE_SECONDS: f64 = 12.0;
/// The most lines shown with the box closed, and with it open, where older ones come back.
const LINES_CLOSED: usize = 6;
const LINES_OPEN: usize = 12;
/// How long a ping stays on the ground and the minimap, in seconds.
const MARK_SECONDS: f64 = 6.0;
/// How long one ripple of it takes.
const RIPPLE_SECONDS: f64 = 1.5;
/// The most lines and pings a player sends in `SEND_WINDOW` seconds: under the relay's own limit
/// (`MAX_TALK` in server/src/protocol.ts), so that the player is told instead of lines vanishing.
const MOST_SENT: usize = 6;
const SEND_WINDOW: f64 = 10.0;
/// The least time between two sounds, in seconds, however much is said.
const SOUND_GAP: f64 = 2.0;
/// How wide the lines and the box are, in points.
const WIDTH: f32 = 330.0;
/// How tall one line is, and the room kept under them for the box, the selection's details and
/// the command bar, in points.
const LINE_HEIGHT: f32 = 27.0;
const BELOW: f32 = 220.0;

/// The most characters of a name the score panel has room for.
const NAME_CHARACTERS: usize = 12;

/// The sound that what just came in makes.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Cue {
    Line,
    Ping,
}

/// What came in since last asked, for the rest of the game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct News {
    pub cue: Option<Cue>,
    /// Where others pinged, for Tab to jump to.
    pub places: Vec<[f64; 2]>,
    /// What others said, for a screen reader.
    pub lines: Vec<String>,
}

#[derive(Clone, Debug)]
struct Line {
    /// Who said it, and their name then; none for the game's own notes.
    from: Option<(PlayerId, String)>,
    /// To the speaker's team alone, where the match has allies to tell apart.
    team: bool,
    text: String,
    /// Where it points, for a ping.
    at: Option<[f64; 2]>,
    age: f64,
}

#[derive(Clone, Debug)]
struct Mark {
    from: PlayerId,
    name: String,
    kind: MarkKind,
    at: [f64; 2],
    age: f64,
}

/// What is being typed.
#[derive(Clone, Debug, Default)]
struct Draft {
    text: String,
    team: bool,
    /// Not drawn yet: the Enter that opened it is still among the frame's keys.
    fresh: bool,
}

pub struct Chat {
    talk: Talk,
    player: PlayerId,
    per_team: usize,
    /// The players met through Quick Match.
    strangers: bool,
    /// Whether typed chat is off: against strangers, until the player turns it on. None before
    /// the first `listen`, which brings the setting.
    off: Option<bool>,
    lines: Vec<Line>,
    marks: Vec<Mark>,
    draft: Option<Draft>,
    /// How long ago each thing sent lately was.
    sent: Vec<f64>,
    since_sound: f64,
}

const fn says(kind: MarkKind) -> &'static str {
    match kind {
        MarkKind::Look => "Look here",
        MarkKind::Attack => "Attack here",
        MarkKind::Help => "Help here",
    }
}

impl Chat {
    pub fn new(talk: Talk, player: PlayerId, per_team: usize, strangers: bool) -> Self {
        Self { talk, player, per_team: per_team.max(1), strangers, off: None, lines: Vec::new(), marks: Vec::new(), draft: None, sent: Vec::new(), since_sound: SOUND_GAP }
    }

    /// Takes in whether chat with strangers is on, and says how to talk as the match opens and
    /// whenever that changes.
    fn set_with_strangers(&mut self, on: bool) {
        let off = self.strangers && !on;
        if self.off == Some(off) {
            return;
        }
        self.off = Some(off);
        if off {
            self.draft = None;
        }
        self.note(crate::input::hotkeys::relabel(match (self.strangers, off) {
            (false, _) => "[Enter] to chat, [H] to ping the map",
            (true, true) => "[H] to ping the map. Chat with Quick Match opponents is off",
            (true, false) => "[Enter] to chat, if your opponent has it on too. [H] to ping the map",
        }));
    }

    pub const fn is_open(&self) -> bool {
        self.draft.is_some()
    }

    /// Opens the box, to the team if asked and there are allies, or says why it stays shut.
    pub fn open(&mut self, team: bool) {
        if self.off.unwrap_or(self.strangers) {
            self.note_once("Chat with Quick Match opponents is off. Turn it on in Settings, Sharing");
            return;
        }
        self.draft = Some(Draft { text: String::new(), team: team && self.has_allies(), fresh: true });
    }

    pub fn close(&mut self) {
        self.draft = None;
    }

    /// What each player is called in the score panel, by player: this one "You", and long names cut
    /// short.
    pub fn names(&self, status: &OnlineStatus) -> Vec<String> {
        (0..self.per_team * 2)
            .map(|slot| match status.players.iter().find(|info| usize::from(info.slot) == slot) {
                _ if slot == self.player.index() => "You".to_string(),
                Some(info) if info.name.chars().count() > NAME_CHARACTERS => info.name.chars().take(NAME_CHARACTERS - 1).chain(['…']).collect(),
                Some(info) => info.name.clone(),
                None => format!("Player {}", slot + 1),
            })
            .collect()
    }

    const fn has_allies(&self) -> bool {
        self.per_team > 1
    }

    /// Whose side a player is on: the first seats are Blue's (`scenario::from_map_teams`).
    fn team_of(&self, player: PlayerId) -> Team {
        if player.index() < self.per_team { Team::Blue } else { Team::Red }
    }

    /// A line from the game itself, to this player alone.
    fn note(&mut self, text: String) {
        self.push(Line { from: None, team: false, text, at: None, age: 0.0 });
    }

    fn push(&mut self, line: Line) {
        self.lines.push(line);
        if self.lines.len() > LINES_OPEN {
            self.lines.remove(0);
        }
    }

    pub fn age(&mut self, dt: f64) {
        self.lines.iter_mut().for_each(|line| line.age += dt);
        self.marks.iter_mut().for_each(|mark| mark.age += dt);
        self.marks.retain(|mark| mark.age < MARK_SECONDS);
        self.sent.iter_mut().for_each(|age| *age += dt);
        self.sent.retain(|age| *age < SEND_WINDOW);
        self.since_sound += dt;
    }

    /// Sends something, or says why it cannot go. Whether it went.
    fn send(&mut self, team: bool, said: Said, status: &OnlineStatus) -> bool {
        let refusal = if status.ended.is_some() || status.reconnecting.is_some() {
            "Not sent: the connection is lost"
        } else if self.sent.len() >= MOST_SENT {
            "Not sent: wait a few seconds"
        } else {
            self.sent.push(0.0);
            self.talk.say(team, said);
            return true;
        };
        self.note_once(refusal);
        false
    }

    /// Says why something was refused: once, however often it is tried.
    fn note_once(&mut self, refusal: &str) {
        if self.lines.last().is_none_or(|line| line.text != refusal || line.age > 2.0) {
            self.note(refusal.to_string());
        }
    }

    /// Pings a place, to the team, or with no allies, to the opponent.
    pub fn ping(&mut self, kind: MarkKind, at: [f64; 2], status: &OnlineStatus) {
        self.send(self.has_allies(), Said::Mark { kind, at }, status);
    }

    /// Takes in what the relay has passed on, from those the player listens to.
    pub fn listen(&mut self, status: &OnlineStatus, from: ChatFrom, with_strangers: bool, map_units: f64) -> News {
        self.set_with_strangers(with_strangers);
        let mut news = News::default();
        for Heard { slot, team, said } in self.talk.take_heard() {
            let player = PlayerId(slot);
            let own = player == self.player;
            let ally = self.team_of(player) == self.team_of(self.player);
            let wanted = match from {
                ChatFrom::Everyone => true,
                ChatFrom::Team => ally,
                ChatFrom::Nobody => own,
            };
            if !wanted || (self.off == Some(true) && matches!(said, Said::Text(_))) {
                continue;
            }
            let name = status.players.iter().find(|info| info.slot == slot).map_or_else(|| format!("Player {}", slot + 1), |info| info.name.clone());
            let (text, at, cue) = match said {
                Said::Text(text) => (text, None, Cue::Line),
                Said::Mark { kind, at } => {
                    let at = at.map(|value| value.clamp(0.0, map_units));
                    // A player's new ping of a kind takes the place of their last.
                    self.marks.retain(|mark| mark.from != player || mark.kind != kind);
                    self.marks.push(Mark { from: player, name: name.clone(), kind, at, age: 0.0 });
                    let (column, row) = minimap::grid_square(map_units, at);
                    (format!("{} ({})", says(kind), minimap::grid_square_name(column, row)), Some(at), Cue::Ping)
                }
            };
            if !own {
                news.lines.push(format!("{name}: {text}"));
                news.places.extend(at);
                // A ping's sound over a line's.
                if news.cue != Some(Cue::Ping) {
                    news.cue = Some(cue);
                }
            }
            self.push(Line { from: Some((player, name)), team: team && self.has_allies(), text, at, age: 0.0 });
        }
        if news.cue.is_some() {
            if self.since_sound < SOUND_GAP {
                news.cue = None;
            } else {
                self.since_sound = 0.0;
            }
        }
        news
    }

    fn color_of(&self, palette: &Palette, player: PlayerId) -> Color32 {
        palette.player(self.team_of(player), player).ui
    }

    /// The pings, on the ground and on the minimap: each in its player's color, with a shape of
    /// its own for each kind, and in words.
    pub fn draw_marks(&self, ctx: &egui::Context, camera: &Camera, heights: &HeightField, pixels_per_point: f32) {
        if self.marks.is_empty() {
            return;
        }
        let palette = Palette::of(ctx);
        let painter = ctx.layer_painter(egui::LayerId::background());
        for mark in &self.marks {
            let ground = [mark.at[0], mark.at[1], heights.height_at(mark.at[0], mark.at[1])];
            if let Some(pixels) = camera.world_to_screen(ground) {
                let at = Pos2::new(pixels[0] as f32 / pixels_per_point, pixels[1] as f32 / pixels_per_point);
                draw_mark(&painter, at, mark, self.color_of(&palette, mark.from));
            }
        }
        let ripples = self.marks.iter().map(|mark| minimap::Ping { at: mark.at, progress: (mark.age / RIPPLE_SECONDS).fract() as f32, color: self.color_of(&palette, mark.from), steady: true });
        minimap::draw_pings(ctx, heights, ripples);
    }

    /// The lines under the minimap, and the box to type in while it is open.
    pub fn show(&mut self, ctx: &egui::Context, status: &OnlineStatus, actions: &mut Vec<UiAction>) {
        let open = self.is_open();
        let top = minimap::below_minimap(ctx).unwrap_or(340.0);
        // No more than fit above the panels along the bottom.
        let room = ((ctx.content_rect().height() - top - BELOW) / LINE_HEIGHT).max(2.0) as usize;
        let shown = if open { LINES_OPEN } else { LINES_CLOSED }.min(room);
        let first = self.lines.len().saturating_sub(shown);
        if !open && self.lines[first..].iter().all(|line| line.age >= LINE_SECONDS) {
            return;
        }
        let palette = Palette::of(ctx);
        egui::Area::new(egui::Id::unique("chat")).anchor(Align2::LEFT_TOP, Vec2::new(4.0, top)).show(ctx, |ui| {
            ui.set_max_width(WIDTH);
            ui.spacing_mut().item_spacing.y = 3.0;
            for (index, line) in self.lines.iter().enumerate().skip(first) {
                let strength = if open { 1.0 } else { (LINE_SECONDS - line.age).clamp(0.0, 1.0) as f32 };
                if strength > 0.0 {
                    self.draw_line(ui, index, line, strength, &palette, actions);
                }
            }
            self.draft_box(ui, status);
        });
    }

    fn draw_line(&self, ui: &mut egui::Ui, index: usize, line: &Line, strength: f32, palette: &Palette, actions: &mut Vec<UiAction>) {
        let mut job = egui::text::LayoutJob::default();
        let mut add = |text: &str, font: egui::FontId, color: Color32| job.append(text, 0.0, egui::TextFormat { font_id: font, color: color.gamma_multiply(strength), ..Default::default() });
        if let Some((player, name)) = &line.from {
            if line.team {
                add("[Team] ", hud::regular(hud::LEAD), hud::DIM_TEXT);
            }
            add(&format!("{name}: "), hud::strong(hud::LEAD), self.color_of(palette, *player));
            add(&line.text, hud::regular(hud::LEAD), hud::TEXT);
        } else {
            add(&line.text, hud::regular(hud::LEAD), hud::DIM_TEXT);
        }
        let frame = egui::Frame::NONE.fill(Color32::from_black_alpha((170.0 * strength) as u8)).corner_radius(3).inner_margin(egui::Margin::symmetric(8, 3));
        let shown = frame.show(ui, |ui| ui.add(egui::Label::new(job).wrap().selectable(false))).response;
        if let Some(at) = line.at {
            let shown = ui.interact(shown.rect, egui::Id::unique(("chat line", index)), egui::Sense::click()).on_hover_text("Click to look there ([Tab] for the latest)");
            if shown.clicked() {
                actions.push(UiAction::CenterCamera([at[0].round() as i32, at[1].round() as i32]));
            }
        }
    }

    /// The box to type in. Enter sends what is in it, or with nothing in it, just closes it.
    fn draft_box(&mut self, ui: &mut egui::Ui, status: &OnlineStatus) {
        let has_allies = self.has_allies();
        let Some(draft) = self.draft.as_mut() else { return };
        let id = egui::Id::unique("chat box");
        if std::mem::take(&mut draft.fresh) {
            // The key that opened it is not one typed into it.
            ui.input_mut(|input| input.events.retain(|event| !matches!(event, egui::Event::Key { key: egui::Key::Enter, .. })));
        }
        // It holds the keyboard as long as it is open, wherever the mouse clicks.
        if !ui.memory(|memory| memory.has_focus(id)) {
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        let enter = ui.input(|input| input.events.iter().any(|event| matches!(event, egui::Event::Key { key: egui::Key::Enter, pressed: true, .. })));
        let tab = ui.input(|input| input.events.iter().any(|event| matches!(event, egui::Event::Key { key: egui::Key::Tab, pressed: true, .. })));
        draft.team ^= tab && has_allies;
        hud::framed(ui, Vec2::new(8.0, 6.0), |ui| {
            ui.horizontal(|ui| {
                if has_allies {
                    let to = if draft.team { "To team" } else { "To everyone" };
                    if ui.button(to).on_hover_text("[Tab] Your team, or everyone").clicked() {
                        draft.team = !draft.team;
                    }
                }
                let edit = egui::TextEdit::singleline(&mut draft.text).id(id).char_limit(MAX_CHAT_CHARS).lock_focus(true).hint_text("Enter sends, Esc closes").font(hud::regular(hud::LEAD)).desired_width(f32::INFINITY);
                ui.add(edit);
            });
        });
        if enter {
            let draft = self.draft.take().expect("open");
            let text = draft.text.trim();
            if !text.is_empty() && !self.send(draft.team, Said::Text(text.to_string()), status) {
                // Kept, to try again.
                self.draft = Some(draft);
            }
        }
    }
}

/// One ping on the ground: ripples going out from the spot, the kind's own shape over it, and
/// who pinged and what they mean.
fn draw_mark(painter: &egui::Painter, at: Pos2, mark: &Mark, color: Color32) {
    let strength = (MARK_SECONDS - mark.age).clamp(0.0, 1.0) as f32;
    let color = color.gamma_multiply(strength);
    let dark = Color32::from_black_alpha((170.0 * strength) as u8);
    // Every stroke over a dark one, to stand out from any ground.
    let circle = |radius: f32, share: f32| {
        painter.circle_stroke(at, radius, Stroke::new(4.5_f32, dark.gamma_multiply(share)));
        painter.circle_stroke(at, radius, Stroke::new(2.5_f32, color.gamma_multiply(share)));
    };
    let line = |points: &[Vec2]| {
        for (width, ink) in [(5.0_f32, dark), (3.0, color)] {
            painter.add(egui::Shape::line(points.iter().map(|&point| at + point).collect(), Stroke::new(width, ink)));
        }
    };
    let ripple = (mark.age / RIPPLE_SECONDS).fract() as f32;
    circle(14.0 + 34.0 * ripple, 1.0 - ripple);
    match mark.kind {
        // An arrow down onto the spot.
        MarkKind::Look => {
            line(&[Vec2::new(0.0, -36.0), Vec2::new(0.0, -6.0)]);
            line(&[Vec2::new(-9.0, -16.0), Vec2::new(0.0, -5.0), Vec2::new(9.0, -16.0)]);
        }
        // A gun sight.
        MarkKind::Attack => {
            circle(14.0, 1.0);
            for direction in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                line(&[direction * 7.0, direction * 21.0]);
            }
        }
        // A shield round the spot.
        MarkKind::Help => {
            line(&[Vec2::new(-13.0, -15.0), Vec2::new(13.0, -15.0), Vec2::new(13.0, 2.0), Vec2::new(0.0, 16.0), Vec2::new(-13.0, 2.0), Vec2::new(-13.0, -15.0)]);
        }
    }
    let label = format!("{}: {}", mark.name, says(mark.kind));
    let ink = Color32::WHITE.gamma_multiply(strength);
    let galley = painter.layout_no_wrap(label, hud::strong(hud::LEAD), ink);
    let rect = Align2::CENTER_TOP.anchor_size(at + Vec2::new(0.0, 26.0), galley.size());
    painter.rect_filled(rect.expand2(Vec2::new(6.0, 2.0)), 3.0, dark);
    painter.galley(rect.min, galley, ink);
    painter.ctx().request_repaint();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::protocol::{ClientMessage, PlayerInfo};

    fn status() -> OnlineStatus {
        let players = ["Ann", "Ben", "Cat", "Dan"].iter().enumerate().map(|(slot, name)| PlayerInfo { slot: slot as u8, name: (*name).to_string(), faction: String::new(), connected: true, ready: true, ai: false, left: false, computer: None, host: false }).collect();
        OnlineStatus { players, ..OnlineStatus::default() }
    }

    fn chat(player: u8, per_team: usize) -> (Chat, Talk) {
        let talk = Talk::default();
        let mut chat = Chat::new(talk.clone(), PlayerId(player), per_team, false);
        // As a match opens: it says how to talk.
        chat.listen(&status(), ChatFrom::Everyone, false, 1_000.0);
        (chat, talk)
    }

    fn sent(talk: &Talk) -> Vec<ClientMessage> {
        talk.exchange(&mut Vec::new())
    }

    fn hear(talk: &Talk, slot: u8, said: Said) {
        talk.exchange(&mut vec![Heard { slot, team: false, said }]);
    }

    fn text(words: &str) -> Said {
        Said::Text(words.to_string())
    }

    /// Runs the interface for one frame with these keys and typing.
    fn frame(ctx: &egui::Context, chat: &mut Chat, events: Vec<egui::Event>) {
        let input = egui::RawInput { events, ..egui::RawInput::default() };
        ctx.run_pass(input, |ctx| chat.show(ctx, &status(), &mut Vec::new())).drop_without_applying_deltas();
    }

    fn key(key: egui::Key) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }
    }

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        hud::install_fonts(&ctx);
        ctx
    }

    #[test]
    fn typing_goes_in_the_box_from_the_first_frame_and_enter_sends_it() {
        let (mut chat, talk) = chat(0, 2);
        let ctx = context();
        frame(&ctx, &mut chat, vec![]);
        chat.open(true);
        // The Enter that opened it comes in the same frame as the first letter.
        frame(&ctx, &mut chat, vec![key(egui::Key::Enter), egui::Event::Text("h".into())]);
        assert!(chat.is_open(), "the key that opened it does not send it");
        frame(&ctx, &mut chat, vec![egui::Event::Text("i all".into())]);
        frame(&ctx, &mut chat, vec![key(egui::Key::Tab)]);
        frame(&ctx, &mut chat, vec![egui::Event::Text("!".into()), key(egui::Key::Enter)]);
        assert!(!chat.is_open());
        let messages = sent(&talk);
        assert!(matches!(&messages[..], [ClientMessage::Chat { team: false, text }] if text == "hi all!"), "{messages:?}");
        // Nothing typed, nothing sent.
        chat.open(true);
        frame(&ctx, &mut chat, vec![]);
        frame(&ctx, &mut chat, vec![key(egui::Key::Enter)]);
        assert!(!chat.is_open() && sent(&talk).is_empty());
    }

    #[test]
    fn the_score_panel_names_the_others_and_you() {
        let mut status = status();
        status.players[2].name = "Bartholomew the Great".into();
        status.players.pop();
        assert_eq!(chat(1, 2).0.names(&status), ["Ann", "You", "Bartholomew…", "Player 4"]);
    }

    #[test]
    fn pings_go_to_the_team_or_with_no_allies_to_the_opponent() {
        for (per_team, to_team) in [(1, false), (2, true)] {
            let (mut chat, talk) = chat(0, per_team);
            chat.ping(MarkKind::Help, [10.4, 20.6], &status());
            let messages = sent(&talk);
            assert!(matches!(&messages[..], [ClientMessage::Mark { team, kind: MarkKind::Help, at: [10, 21] }] if *team == to_team), "{messages:?}");
        }
    }

    #[test]
    fn a_ping_shows_sounds_and_is_somewhere_to_jump_to() {
        let (mut chat, talk) = chat(0, 1);
        hear(&talk, 1, Said::Mark { kind: MarkKind::Attack, at: [100.0, 5_000.0] });
        let news = chat.listen(&status(), ChatFrom::Everyone, false, 1_000.0);
        assert_eq!(news, News { cue: Some(Cue::Ping), places: vec![[100.0, 1_000.0]], lines: vec!["Ben: Attack here (A1)".to_string()] });
        assert_eq!(chat.marks.len(), 1);
        // Another of the same moves it, quietly so soon after.
        hear(&talk, 1, Said::Mark { kind: MarkKind::Attack, at: [900.0, 0.0] });
        assert_eq!(chat.listen(&status(), ChatFrom::Everyone, false, 1_000.0).cue, None);
        assert_eq!(chat.marks.iter().map(|mark| mark.at).collect::<Vec<_>>(), [[900.0, 0.0]]);
        chat.age(MARK_SECONDS);
        assert!(chat.marks.is_empty());
        // One's own makes no sound.
        hear(&talk, 0, text("mine"));
        assert_eq!(chat.listen(&status(), ChatFrom::Everyone, false, 1_000.0), News::default());
    }

    #[test]
    fn only_those_the_player_listens_to_are_shown() {
        for (from, expected) in [(ChatFrom::Everyone, vec!["Ann", "Ben", "Cat"]), (ChatFrom::Team, vec!["Ann", "Ben"]), (ChatFrom::Nobody, vec!["Ann"])] {
            let (mut chat, talk) = chat(0, 2);
            for slot in 0..3 {
                hear(&talk, slot, text("hello"));
            }
            chat.listen(&status(), from, false, 1_000.0);
            let names: Vec<String> = chat.lines.iter().filter_map(|line| line.from.as_ref().map(|(_, name)| name.clone())).collect();
            assert_eq!(names, expected, "{from:?}");
        }
    }

    #[test]
    fn strangers_only_ping_until_the_player_turns_chat_on() {
        let talk = Talk::default();
        let mut chat = Chat::new(talk.clone(), PlayerId(0), 1, true);
        chat.open(false);
        assert!(!chat.is_open(), "shut before the setting is known");
        hear(&talk, 1, text("rude words"));
        hear(&talk, 1, Said::Mark { kind: MarkKind::Look, at: [10.0, 10.0] });
        let news = chat.listen(&status(), ChatFrom::Everyone, false, 1_000.0);
        assert_eq!(news.lines, ["Ben: Look here (A8)"]);
        assert!(!chat.lines.iter().any(|line| line.text.contains("rude")));
        chat.open(false);
        chat.open(false);
        assert!(!chat.is_open());
        assert_eq!(chat.lines.iter().rev().take_while(|line| line.text.contains("Settings")).count(), 1);
        chat.ping(MarkKind::Look, [0.0; 2], &status());
        assert_eq!(sent(&talk).len(), 1);

        hear(&talk, 1, text("hello"));
        assert_eq!(chat.listen(&status(), ChatFrom::Everyone, true, 1_000.0).lines, ["Ben: hello"]);
        chat.open(false);
        assert!(chat.is_open());
        // Off again closes the box.
        chat.listen(&status(), ChatFrom::Everyone, false, 1_000.0);
        assert!(!chat.is_open());
    }

    #[test]
    fn too_much_or_no_connection_is_said_and_not_sent() {
        let (mut chat, talk) = chat(0, 1);
        for _ in 0..10 {
            chat.ping(MarkKind::Look, [0.0; 2], &status());
        }
        assert_eq!(sent(&talk).len(), MOST_SENT);
        assert_eq!(chat.lines.iter().filter(|line| line.text.contains("wait")).count(), 1);
        chat.age(SEND_WINDOW);
        let lost = OnlineStatus { reconnecting: Some(web_time::Instant::now()), ..status() };
        chat.ping(MarkKind::Look, [0.0; 2], &lost);
        assert!(sent(&talk).is_empty());
        assert!(chat.lines.last().is_some_and(|line| line.text.contains("connection")));
    }
}
