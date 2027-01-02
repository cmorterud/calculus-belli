//! The running match as the window sees it: its driver, its snapshots and its clock.

use std::sync::Arc;

use sim_engine::driver::{CommandSource, DriverOptions, SimDriver};
use sim_engine::game_menu::GameMenu;
use sim_engine::net::OnlineMatch;
use sim_engine::net::lockstep::OnlineStatus;
use sim_engine::player_colors::PlayerColors;
use sim_engine::replay::{MapRef, Replay, ReplayHeader};
use sim_engine::sim::commands::SimCommand;
use sim_engine::sim::components::Team;
use sim_engine::sim::scenario::Scenario;
use sim_engine::sim::world::SimSnapshot;
use sim_engine::sim_worker::MatchRecipe;

use winit::event_loop::ActiveEventLoop;

use super::online::{OnlineEnd, offers_watching, watch_link};
use super::saves::Resume;

/// The team the person at this machine plays: Blue, unless they took a seat on Red.
static PLAYER_TEAM_CODE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn player_team() -> Team {
    if PLAYER_TEAM_CODE.load(std::sync::atomic::Ordering::Relaxed) == 1 {
        Team::Red
    } else {
        Team::Blue
    }
}

pub fn set_player_team(team: Team) {
    PLAYER_TEAM_CODE.store(u8::from(team == Team::Red), std::sync::atomic::Ordering::Relaxed);
}

/// The soak's match for a seed, played out to the soak's time limit.
pub const fn watch_source(seed: u64, per_team: usize, map_units: i32) -> CommandSource {
    CommandSource::AiVsAi { seed, ticks: sim_engine::soak::match_tick_limit(per_team, map_units) }
}

/// The most ticks kept for what happened in them, ten seconds' worth: back from a hidden tab,
/// where frames stop, what is older than that is over and done with.
const MOST_SKIPPED: usize = 100;

/// Everything the window needs from the running simulation.
pub struct Session {
    /// Each player's color, given out before the match starts (`player_colors`).
    pub colors: PlayerColors,
    pub driver: Option<SimDriver>,
    pub previous: Arc<SimSnapshot>,
    pub current: Arc<SimSnapshot>,
    /// The snapshots before `previous` that came and went since the last frame, when it took in
    /// more than one: at a low frame rate, after a hitch, or sped up. No frame draws them, but
    /// what happened in them is still shown, heard and told (`steps`).
    pub skipped: Vec<Arc<SimSnapshot>>,
    /// How many snapshots this frame has taken.
    taken: usize,
    /// Paces the snapshots, so that uneven ones still move evenly (`playback`).
    pub playback: sim_engine::playback::Playback<Arc<SimSnapshot>>,
    /// An online match's connection state; the clock then belongs to the relay.
    pub online: Option<Arc<std::sync::Mutex<OnlineStatus>>>,
    /// How watching someone else's online match goes, in place of `online`: that match's clock is
    /// not this machine's, but when it shows here is.
    pub spectating: Option<Arc<std::sync::Mutex<OnlineStatus>>>,
    /// Where others can watch this online match (`online::watch_link`).
    pub watch_link: Option<String>,
    /// An online match's seat and rematch switch, for its end.
    pub online_end: Option<OnlineEnd>,
    /// An online match's chat and pings.
    pub chat: Option<sim_engine::chat::Chat>,
    /// Reports the match to the world tally, where it counts (`world_tally`).
    pub tally: Option<sim_engine::world_tally::Reporter>,
    /// Tells the site how far the match gets, in the browser (`player_counts`).
    pub counts: Option<sim_engine::player_counts::MatchCounts>,
    /// Keeps the match in the replay vault as it is played (`replay_vault`).
    pub vault: Option<sim_engine::replay_vault::Recorder>,
}

/// What a recorded match is, for its replay's header.
#[derive(Clone)]
pub struct RecordAs {
    pub map: MapRef,
    pub seed: u64,
    pub per_team: usize,
    /// The number of each player's start, where they were chosen.
    pub starts: Vec<u8>,
    /// The person's seat, if one plays.
    pub human: Option<usize>,
    /// The map's name as the match shows it, for the replay vault's list.
    pub map_name: String,
}

impl Session {
    /// `recipe` is what built `scenario`, where it can be built again: in the browser, the
    /// match then runs in a worker, off the page's thread (`sim_worker`).
    ///
    /// `resume` is a saved match to go on with (`saves`), checked to be one of this match.
    pub fn start(scenario: Scenario, source: CommandSource, options: DriverOptions, record: Option<RecordAs>, recipe: Option<MatchRecipe>, resume: Option<&Resume>) -> Self {
        // A match the person plays is kept in the vault as it goes; a watched one once saved.
        let mut vault = record.as_ref().map(|record| sim_engine::replay_vault::Recorder::new(&record.map_name, record.per_team, record.human.map(|seat| scenario.world.players[seat])));
        let recording = record.map(|record| {
            let players = scenario.world.players.clone();
            let header = Replay::header_for(&scenario.world, record.seed, record.map, record.per_team, |slot| if record.human == Some(slot) { "Player".to_string() } else { sim_engine::observer::default_name(&players, slot, None) });
            Replay::new(ReplayHeader { starts: record.starts, ..header })
        });
        let start = match resume {
            Some(resume) => {
                let start = resume.start();
                // Without its replay so far, there is nothing whole to keep.
                vault = vault.filter(|_| start.recording.is_some()).map(|recorder| resume.recorder(recorder));
                start
            }
            None => recording.into(),
        };
        let colors = PlayerColors::assign(&scenario.world.players);
        #[cfg(target_arch = "wasm32")]
        let driver = match recipe {
            Some(recipe) => SimDriver::start_in_worker(recipe, scenario, source, true, options, start),
            None => SimDriver::start_recorded(scenario, source, true, options, start),
        };
        #[cfg(not(target_arch = "wasm32"))]
        let driver = {
            let _ = recipe;
            SimDriver::start_recorded(scenario, source, true, options, start)
        };
        Self {
            colors,
            driver: Some(driver),
            previous: Arc::new(SimSnapshot::default()),
            current: Arc::new(SimSnapshot::default()),
            skipped: Vec::new(),
            taken: 0,
            playback: sim_engine::playback::Playback::default(),
            online: None,
            spectating: None,
            watch_link: None,
            online_end: None,
            chat: None,
            tally: None,
            counts: None,
            vault,
        }
    }

    /// A session showing one snapshot, with nothing running behind it, for tests.
    #[cfg(test)]
    pub fn still(snapshot: SimSnapshot, players: &[Team]) -> Self {
        let current = Arc::new(snapshot);
        Self {
            colors: PlayerColors::assign(players),
            driver: None,
            previous: Arc::clone(&current),
            current,
            skipped: Vec::new(),
            taken: 0,
            playback: sim_engine::playback::Playback::default(),
            online: None,
            spectating: None,
            watch_link: None,
            online_end: None,
            chat: None,
            tally: None,
            counts: None,
            vault: None,
        }
    }

    /// `in_worker` is whether the browser may run it off the page's thread.
    pub fn start_online(scenario: Scenario, online: OnlineMatch, viewer: Option<Team>, in_worker: bool) -> Self {
        let status = online.status();
        let watched = online.is_watched();
        let link = watch_link(&online.seat().server, &online.match_id);
        let online_end = (!watched).then(|| OnlineEnd { seat: online.seat(), slot: online.player.0, name: online.name().to_string(), rematch: online.rematch_switch(), joining: std::cell::Cell::new(false) });
        let chat = (!watched).then(|| sim_engine::chat::Chat::new(online.talk(), online.player, online.settings.per_team, online.settings.strangers));
        let colors = PlayerColors::assign(&scenario.world.players);
        #[cfg(target_arch = "wasm32")]
        let driver = SimDriver::start_online(scenario, online, viewer, in_worker);
        #[cfg(not(target_arch = "wasm32"))]
        let driver = {
            let _ = in_worker;
            SimDriver::start_online(scenario, online, viewer)
        };
        Self {
            online_end,
            chat,
            watch_link: (watched || offers_watching()).then_some(link),
            colors,
            driver: Some(driver),
            previous: Arc::new(SimSnapshot::default()),
            current: Arc::new(SimSnapshot::default()),
            skipped: Vec::new(),
            taken: 0,
            playback: sim_engine::playback::Playback::default(),
            online: (!watched).then(|| Arc::clone(&status)),
            spectating: watched.then_some(status),
            tally: None,
            counts: None,
            vault: None,
        }
    }

    /// Starts a frame: what the last one skipped has been shown.
    pub fn start_frame(&mut self) {
        self.skipped.clear();
        self.taken = 0;
    }

    /// Makes `snapshot` the one shown. The first of a frame follows on from what the last frame
    /// showed, and any after it leave out a tick that no frame draws.
    pub fn show_next(&mut self, snapshot: Arc<SimSnapshot>) {
        let from = self.current.tick;
        let before = std::mem::replace(&mut self.previous, std::mem::replace(&mut self.current, snapshot));
        self.taken += 1;
        if self.current.tick < from || self.current.tick - from > 1 {
            // After a seek, nothing happens between the snapshots either side of it.
            self.skipped.clear();
            if self.current.tick.abs_diff(from) > 1 {
                self.previous = Arc::clone(&self.current);
            }
        } else if self.taken > 1 {
            if self.skipped.len() == MOST_SKIPPED {
                self.skipped.remove(0);
            }
            self.skipped.push(before);
        }
    }

    /// Every step from one snapshot to the next that this frame is the first to show, oldest
    /// first, and the one it draws last. Look at each once: the last is drawn by later frames too.
    pub fn steps(&self) -> impl DoubleEndedIterator<Item = (&SimSnapshot, &SimSnapshot)> + ExactSizeIterator {
        let shown = |index: usize| -> &SimSnapshot {
            match index.checked_sub(self.skipped.len()) {
                None => &self.skipped[index],
                Some(0) => &self.previous,
                Some(_) => &self.current,
            }
        };
        (0..self.skipped.len() + 1).map(move |index| (shown(index), shown(index + 1)))
    }

    /// How watching someone else's online match goes, if that is what this is.
    pub fn watch_status(&self) -> Option<sim_engine::net::watch::WatchStatus> {
        self.spectating.as_ref()?.lock().ok()?.watch
    }

    pub fn send(&self, command: SimCommand) {
        if let Some(driver) = &self.driver {
            driver.send(command);
            #[cfg(target_arch = "wasm32")]
            sim_engine::player_counts::ordered();
        }
    }
}

/// Stops or restarts the game clock, which only the one human player controls for now.
pub fn toggle_pause(session: &Session) {
    // Online, the relay keeps the time for everyone.
    if session.online.is_some() {
        return;
    }
    if let Some(driver) = &session.driver {
        driver.set_paused(!driver.is_paused());
    }
}

/// Opens the game menu, stopping the clock if it is running and the match is not online, where
/// the relay keeps the time.
pub fn open_menu(menu: &mut GameMenu, session: &Session) {
    if menu.is_open() {
        return;
    }
    let pause = session.online.is_none() && session.driver.as_ref().is_some_and(|driver| !driver.is_paused());
    if pause {
        if let Some(driver) = &session.driver {
            driver.set_paused(true);
        }
    }
    menu.open(pause);
}

/// Closes the game menu, starting the clock again if opening it stopped it.
pub fn close_menu(menu: &mut GameMenu, session: &Session) {
    if menu.close() {
        if let Some(driver) = &session.driver {
            driver.set_paused(false);
        }
    }
}

/// Leaves the game: in the browser, back to the site's front page; on the desktop, it quits.
pub fn leave_game(target: &ActiveEventLoop) {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = target;
        super::page::ask_before_leaving(false);
        if let Some(location) = web_sys::window().map(|window| window.location()) {
            let page = sim_engine::player_counts::carried(&location.pathname().unwrap_or_else(|_| "/".to_string()));
            // Once the page has kept the match in the replay vault.
            if !sim_engine::replay_vault::web::then_go(&page) {
                let _ = location.set_href(&page);
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    target.exit();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session {
        Session::still(SimSnapshot { tick: 10, ..SimSnapshot::default() }, &[Team::Blue, Team::Red])
    }

    /// A frame that takes in `ticks`, and the steps it shows.
    fn frame(session: &mut Session, ticks: impl IntoIterator<Item = u32>) -> Vec<(u32, u32)> {
        session.start_frame();
        for tick in ticks {
            session.show_next(Arc::new(SimSnapshot { tick, ..SimSnapshot::default() }));
        }
        session.steps().map(|(before, now)| (before.tick, now.tick)).collect()
    }

    /// Until 2026-12-31 a frame that took in several ticks looked only at the last, so what blew
    /// up in the others was never seen or heard.
    #[test]
    fn every_tick_is_looked_at_however_many_a_frame_takes_in() {
        let mut session = session();
        assert_eq!(frame(&mut session, [11]), [(10, 11)]);
        assert_eq!(frame(&mut session, [12, 13, 14]), [(11, 12), (12, 13), (13, 14)]);
        assert_eq!(frame(&mut session, []), [(13, 14)], "what was skipped is shown once");
        assert_eq!(frame(&mut session, [15]), [(14, 15)]);
    }

    #[test]
    fn nothing_happens_across_a_seek() {
        let mut session = session();
        assert_eq!(frame(&mut session, [11, 12, 500]), [(500, 500)]);
        assert_eq!(frame(&mut session, [501, 90, 91, 92]), [(90, 90), (90, 91), (91, 92)]);
    }

    #[test]
    fn a_long_time_away_keeps_only_the_latest() {
        let mut session = session();
        let steps = frame(&mut session, 11..5_000);
        assert_eq!(steps.len(), MOST_SKIPPED + 1);
        assert_eq!(steps.last(), Some(&(4_998, 4_999)));
        assert!(steps.windows(2).all(|pair| pair[0].1 == pair[1].0));
    }
}
