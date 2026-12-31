//! Saving the match being played, and going on with a saved one (`sim_engine::saves`).

use std::sync::Arc;

use sim_engine::campaign_panel::clock;
use sim_engine::driver::{self, SimDriver, Start};
use sim_engine::replay_vault::{self, new_id, now_seconds, Recorder};
use sim_engine::saves::{pack_figures, Entry, PutSlot, SavedMatch, View, SAVE_EVERY_TICKS, SHORTEST_TICKS};
use sim_engine::sim::scenario::MapSource;

use web_time::Instant;
use winit::event_loop::ActiveEventLoop;

use super::game::Game;
use super::online::open_saved_match;
use super::options::Options;
use super::plan::Plan;
use super::replays::{VaultSave, keep_in_vault, report_vault};
use super::session::leave_game;

/// How long leaving waits for the match to be saved before it leaves anyway.
const LEAVE_AFTER_SECONDS: u64 = 8;

/// A saved match opened, to go on with.
pub struct Resume {
    pub saved: SavedMatch,
    /// Its replay's entry in the vault, if it is still there.
    pub kept_replay: Option<replay_vault::Entry>,
}

impl Resume {
    /// Reads a saved match, and sets the options and map to the ones it was played with.
    pub fn open(saved: SavedMatch, kept_replay: Option<replay_vault::Entry>, options: &mut Options) -> Result<(Self, MapSource), String> {
        let settings = &saved.settings;
        let source = settings.map.resolve_at(settings.per_team, &settings.starts)?;
        options.seed = Some(settings.seed);
        options.per_team = settings.per_team;
        options.no_fog = !settings.fog;
        options.factions.clone_from(&settings.factions);
        options.difficulty = Some(settings.difficulty);
        options.strategy = Some(settings.strategy.clone()).filter(|name| sim_engine::ai_strategy::Strategy::named(name).is_some());
        options.seats.clone_from(&settings.seats);
        options.starts.clone_from(&settings.starts);
        options.guide = settings.guide;
        options.fast_forward = 0;
        (options.watch, options.battle) = (false, false);
        Ok((Self { saved, kept_replay }, source))
    }

    /// Whether the match opens in this game: the reason if not.
    pub fn check(&self, plan: &Plan) -> Result<(), String> {
        driver::check_saved(plan.scenario(), plan.source(), &self.saved.moment).map_err(|error| error.to_string())
    }

    /// The recorder to go on keeping its replay with (`Recorder::go_on`).
    pub fn recorder(&self, new: Recorder) -> Recorder {
        match &self.saved.entry.replay {
            Some(id) => new.go_on(id, self.kept_replay.as_ref(), self.saved.entry.ticks),
            None => new,
        }
    }

    /// The match where it was saved. Its recording goes on only if there is one.
    pub fn start(&self) -> Start {
        Start { recording: self.saved.recording(), saved: Some(Arc::from(self.saved.moment.as_slice())) }
    }
}

/// Reads a saved match, and its replay's entry in the vault: from a file on the desktop, or by its
/// id from the page's store.
#[cfg_attr(not(target_arch = "wasm32"), allow(clippy::unused_async))]
pub async fn load(which: &str) -> Result<(SavedMatch, Option<replay_vault::Entry>), String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let bytes = std::fs::read(which).map_err(|error| format!("cannot read {which}: {error}"))?;
        let mut saved = SavedMatch::from_bytes(&bytes)?;
        // By the file's name, should someone have renamed it.
        if let Some(id) = std::path::Path::new(which).file_stem().and_then(|name| name.to_str()) {
            saved.entry.id = id.to_string();
        }
        let vault = replay_vault::disk::open(&replay_vault::disk::folder());
        let kept = saved.entry.replay.as_ref().and_then(|id| vault.get(id).cloned());
        Ok((saved, kept))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let saved = SavedMatch::from_bytes(&sim_engine::saves::web::load(which).await?)?;
        let kept = match &saved.entry.replay {
            Some(id) => replay_vault::web::entry(id).await,
            None => None,
        };
        Ok((saved, kept))
    }
}

/// What happens once the match is saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum After {
    /// Nothing: it goes on.
    Stay,
    /// To the front page, or out of the game on the desktop.
    Leave,
    /// The window was closed.
    Quit,
    /// Go on with this saved match instead.
    Load(String),
}

/// What a frame is to do about a save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Tell the player what came of the save they asked for.
    Tell(Result<(), String>),
    /// Now leave, or load another.
    Go(After),
}

/// Saves the match as it is played.
pub struct Saver {
    /// Names the match's own save.
    match_id: String,
    /// The tick the last save was at, or was asked for at.
    saved_tick: u32,
    /// The save asked of the simulation: by the player, or by the game.
    asked: Option<bool>,
    after: After,
    /// When leaving was asked for.
    since: Option<Instant>,
    /// Being written, and whether the player asked.
    writing: Option<(PutSlot, bool)>,
    /// The match ended, and its own save is gone.
    ended: bool,
}

impl Saver {
    pub fn new(plan: &Plan, resume: Option<&Resume>) -> Self {
        // A match going on from its own save keeps it up to date; one going on from the player's
        // leaves the match's own as it was, further on.
        let match_id = match resume {
            Some(resume) if resume.saved.entry.automatic => resume.saved.entry.id.clone(),
            _ => format!("{}_kept", new_id(now_seconds(), &plan.map_name, plan.map_source.per_team())),
        };
        Self { match_id, saved_tick: resume.map_or(0, |resume| resume.saved.entry.ticks), asked: None, after: After::Stay, since: None, writing: None, ended: false }
    }

    /// Whether the simulation is to be asked for a save now, as the match has gone on for a while
    /// since the last.
    pub fn due(&mut self, tick: u32) -> bool {
        let due = !self.ended && self.asked.is_none() && self.writing.is_none() && tick >= self.saved_tick.saturating_add(SAVE_EVERY_TICKS);
        if due {
            self.ask(tick, false);
        }
        due
    }

    /// The player asked for a save.
    pub fn ask_for_player(&mut self, tick: u32) {
        self.ask(tick, true);
    }

    fn ask(&mut self, tick: u32, player: bool) {
        self.saved_tick = tick;
        self.asked = Some(player || self.asked == Some(true));
    }

    /// Saves the match for the last time, and then does `after`. False where there is nothing
    /// worth keeping, and it can be done at once.
    pub fn leave(&mut self, tick: u32, after: After) -> bool {
        if self.ended || tick < SHORTEST_TICKS {
            return false;
        }
        self.after = after;
        self.since = Some(Instant::now());
        self.ask(tick, false);
        true
    }

    pub fn is_leaving(&self) -> bool {
        self.since.is_some()
    }

    /// The match ended: nothing is left to go on with. Its own save goes.
    pub fn end(&mut self) {
        if !self.ended {
            self.ended = true;
            remove(&self.match_id);
        }
    }

    /// The entry for a save at `tick` that has come from the simulation, or nothing if the match
    /// has ended since.
    pub fn entry(&mut self, plan: &Plan, tick: u32, replay: Option<String>) -> Option<(Entry, bool)> {
        let player = self.asked.take()?;
        if self.ended {
            return None;
        }
        let saved_at = now_seconds();
        let id = if player { format!("{}_{tick}", new_id(saved_at, &plan.map_name, plan.map_source.per_team())) } else { self.match_id.clone() };
        Some((Entry { id, saved_at, map: plan.map_name.clone(), kind: plan.kind(), ticks: tick, automatic: !player, game_version: sim_engine::VERSION.to_string(), replay }, player))
    }

    /// Writes a save. What came of it comes from `poll`.
    pub fn write(&mut self, saved: &SavedMatch, player: bool) {
        let slot = PutSlot::default();
        #[cfg(not(target_arch = "wasm32"))]
        {
            use sim_engine::saves::disk;
            let result = disk::put(&disk::folder(), saved).map(|path| path.display().to_string());
            *slot.lock().expect("just made") = Some(result);
        }
        #[cfg(target_arch = "wasm32")]
        sim_engine::saves::web::put(saved, Arc::clone(&slot));
        self.writing = Some((slot, player));
    }

    /// The simulation could not save the match.
    pub fn failed(&mut self, why: String) {
        let player = self.asked.take() == Some(true);
        self.writing = Some((Arc::new(std::sync::Mutex::new(Some(Err(why)))), player));
    }

    /// What there is to do now, if anything.
    pub fn poll(&mut self) -> Option<Outcome> {
        let written = self.writing.as_ref().and_then(|(slot, player)| slot.lock().ok()?.take().map(|result| (result, *player)));
        if let Some((result, player)) = written {
            self.writing = None;
            if player {
                return Some(Outcome::Tell(result.map(|_| ())));
            }
            if let Err(why) = result {
                eprintln!("the match could not be saved: {why}");
            }
        }
        let late = self.since.is_some_and(|since| since.elapsed().as_secs() >= LEAVE_AFTER_SECONDS);
        let done = self.since.is_some() && self.asked.is_none() && self.writing.is_none();
        if done || late {
            self.since = None;
            return Some(Outcome::Go(std::mem::replace(&mut self.after, After::Stay)));
        }
        None
    }
}

/// Deletes a saved match.
pub fn remove(id: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    sim_engine::saves::disk::remove(&sim_engine::saves::disk::folder(), id);
    #[cfg(target_arch = "wasm32")]
    sim_engine::saves::web::remove(id);
}

/// What the menu says over a saved match, before the player goes on with it.
pub fn welcome_back(saved: &SavedMatch) -> String {
    let at = clock(saved.entry.ticks);
    let mut text = format!("{}, {at} in, as you left it.", saved.entry.map);
    if saved.from_another_version() {
        text += &format!(" It was saved with an earlier version of the game ({}): it goes on under this version's rules, and its replay is no longer kept.", saved.entry.game_version);
    }
    text
}

impl Game {
    /// Whether the match can be saved as it stands: one still going, and far enough in.
    pub fn can_save_now(&self) -> bool {
        self.saver.is_some() && !self.is_decided() && self.session.current.tick >= SHORTEST_TICKS
    }

    /// Whether the match, or the campaign level, has been won or lost.
    fn is_decided(&self) -> bool {
        let current = &self.session.current;
        current.match_result.is_some() || current.campaign.as_ref().is_some_and(|level| level.outcome.is_some())
    }

    fn request_save(&self) {
        if let Some(driver) = &self.session.driver {
            driver.request_save();
        }
    }

    /// The player asked for a save, from the menu.
    pub fn save_for_player(&mut self) {
        if let Some(saver) = self.saver.as_mut() {
            saver.ask_for_player(self.session.current.tick);
            self.game_menu.note = Some("Saving the match...".to_string());
            self.request_save();
        }
    }

    /// Saves the match to go on with later, and then does `after`, in a frame or two. False where
    /// there is nothing to save, and it can be done at once.
    pub fn save_and_go(&mut self, after: After) -> bool {
        let saving = self.can_save_now() && self.saver.as_mut().is_some_and(|saver| saver.leave(self.session.current.tick, after));
        if saving {
            self.request_save();
        }
        saving
    }

    /// Saves the match every so often and as asked, and leaves once what was asked for is saved.
    pub fn save_when_due(&mut self, target: &ActiveEventLoop) {
        let decided = self.is_decided();
        let tick = self.session.current.tick;
        let Some(saver) = self.saver.as_mut() else { return };
        if decided {
            saver.end();
        }
        if saver.due(tick) {
            self.request_save();
        }
        if let Some(saved) = self.session.driver.as_ref().and_then(SimDriver::take_saved) {
            self.keep_saved(saved);
        }
        match self.saver.as_mut().and_then(Saver::poll) {
            Some(Outcome::Tell(result)) => {
                self.game_menu.note = Some(match result {
                    Ok(()) => format!("Saved, {} in. It is under Saved matches.", clock(tick)),
                    Err(why) => format!("The match could not be saved: {why}"),
                });
            }
            Some(Outcome::Go(after)) => self.go(after, target),
            None => {}
        }
    }

    /// Writes down a match the simulation has saved, with what is on the player's screen.
    fn keep_saved(&mut self, saved: driver::Saved) {
        let driver::Saved { tick, bytes, recording } = saved;
        let Some(saver) = self.saver.as_mut() else { return };
        let moment = match bytes {
            Ok(moment) => moment,
            Err(why) => return saver.failed(why),
        };
        let replay = recording.as_ref().and(self.session.vault.as_ref()).map(|recorder| recorder.id.clone());
        let Some((entry, player)) = saver.entry(&self.plan, tick, replay) else { return };
        let [x, y] = self.camera.focus();
        let view = View {
            camera: [x, y, self.camera.altitude()],
            groups: self.hands.control_groups.all().clone(),
            guide_step: self.guide.as_ref().map_or(0, sim_engine::guide::Guide::step_index),
            tally: self.session.tally.as_ref().map(|tally| tally.key().to_string()),
            figures: pack_figures(&self.watcher.history),
        };
        saver.write(&SavedMatch::new(entry, self.plan.settings(), view, moment, recording.as_ref()), player);
    }

    /// Leaves the match, or goes on with another, its replay kept.
    pub fn go(&mut self, after: After, target: &ActiveEventLoop) {
        match after {
            After::Stay => {}
            After::Quit => self.quit(target),
            After::Leave => {
                self.let_go_of_match();
                leave_game(target);
            }
            After::Load(id) => {
                self.let_go_of_match();
                open_saved_match(&id);
            }
        }
    }

    pub fn quit(&mut self, target: &ActiveEventLoop) {
        self.let_go_of_match();
        target.exit();
    }

    fn let_go_of_match(&mut self) {
        report_vault(keep_in_vault(&mut self.session, VaultSave::Now));
        if let Some(driver) = &self.session.driver {
            driver.leave();
        }
    }
}
