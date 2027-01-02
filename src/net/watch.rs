//! Watching an online match as it is played (server/src/watch.ts). The relay sends a watcher the
//! players' turns a few minutes late, and their machine plays the match from them, AIs and all, as
//! a player's does (`Lockstep`). Nobody waits for a watcher, so they may stop the match, play it
//! faster, or fall further behind: when its ticks run is decided here.
#![allow(clippy::disallowed_types)]

use std::collections::BTreeMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use web_time::Instant;

use crate::driver::{MAX_SPEED, TICK_DURATION};
use crate::sim::world::SimWorld;

/// The seat the relay tells a watcher they have, which is nobody's (`WATCHER_SLOT` in
/// server/src/protocol.ts).
pub const WATCHER_SLOT: u8 = 255;
/// A watcher's ping, always this very text, which Cloudflare answers without waking the match
/// (`WATCH_PING` there), and how often it goes.
pub const WATCH_PING: &str = r#"{"t":"ping","id":4294967295}"#;
pub const WATCH_PING_EVERY: Duration = Duration::from_secs(3);

/// The turns come ten at a time, once a second. Played at their own speed with this many in hand, they
/// do not run out before the next come.
const IN_HAND: u32 = 16;
/// Further back than this from the latest turn there is, a watcher is offered to catch up.
const FAR_BACK: u32 = IN_HAND + 50;
/// The most ticks run back to back before a picture of how far it has got, catching up.
const CATCH_UP_TICKS: u32 = 50;

/// How the match itself stands, as the relay last said.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Live {
    /// The turn the players are at.
    pub turn: u32,
    /// How many turns later a watcher is sent each.
    pub behind: u32,
    /// It waits for one of its players.
    pub paused: bool,
    /// All of it has been played, and comes at once.
    #[serde(default)]
    pub over: bool,
}

/// What a watcher is shown of how their watching goes.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchStatus {
    pub live: Live,
    /// The tick shown.
    pub tick: u32,
    /// Playing as fast as it can, to get to the latest there is.
    pub catching_up: bool,
    /// Everything that has come has been played.
    pub waiting: bool,
    /// Well behind the latest there is, which catching up would get to.
    pub far_back: bool,
    /// At the latest there is, where nothing can go faster than the match itself.
    pub at_edge: bool,
}

/// A match being watched: when its ticks run, and whether they still are what the players saw.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Watching {
    live: Option<Live>,
    /// From its first turn at its own speed, rather than from the latest there is.
    from_start: bool,
    catching_up: bool,
    /// Waiting to have a few turns in hand again.
    waiting: bool,
    /// When the next tick is due.
    #[serde(skip)]
    next: Option<Instant>,
    /// The players' checksums, by tick, that this machine has yet to get to.
    sums: BTreeMap<u32, String>,
}

impl Watching {
    pub const fn new(from_start: bool) -> Self {
        Self { live: None, from_start, catching_up: false, waiting: true, next: None, sums: BTreeMap::new() }
    }

    /// The relay says how the match stands, which it does before it sends any turns.
    pub fn stands(&mut self, live: Live) {
        // A match that is over is watched like a film. One still going, from where it is now.
        if self.live.is_none() {
            self.catching_up = !live.over && !self.from_start;
        }
        self.live = Some(live);
    }

    /// Goes to the latest turn there is, as fast as this machine can.
    pub fn catch_up(&mut self) {
        self.catching_up = true;
    }

    /// The players' checksums for ticks to come.
    pub fn told(&mut self, sums: Vec<(u32, String)>) {
        self.sums.extend(sums);
    }

    /// Whether the world is as the players' was, after a tick for which they said how theirs was.
    pub fn is_same(&mut self, world: &SimWorld) -> bool {
        self.sums = self.sums.split_off(&world.current_tick);
        self.sums.remove(&world.current_tick).is_none_or(|sum| sum == world.compute_checksum().to_string())
    }

    /// How many ticks to run now, with `backlog` turns there to run, and no more to come if `over`.
    pub fn due(&mut self, now: Instant, backlog: u32, over: bool, paused: bool, speed: u32) -> u32 {
        if paused || self.live.is_none() {
            self.next = None;
            return 0;
        }
        if self.catching_up {
            self.next = None;
            let ahead = if over { backlog } else { backlog.saturating_sub(IN_HAND) };
            if ahead > 0 {
                self.waiting = false;
                return ahead.min(CATCH_UP_TICKS);
            }
            self.catching_up = backlog == 0 && !over && self.waiting;
        }
        self.waiting = !over && backlog < if self.waiting { IN_HAND } else { 1 };
        if self.waiting || backlog == 0 {
            self.next = None;
            return 0;
        }
        // Nothing is gained by going faster than the turns come.
        let speed = if over || backlog > IN_HAND { speed.clamp(1, MAX_SPEED) } else { 1 };
        let interval = TICK_DURATION / speed;
        let next = self.next.unwrap_or(now);
        if now < next {
            return 0;
        }
        // Fallen behind, it runs slower instead of in a burst.
        self.next = Some(if now.duration_since(next) > TICK_DURATION { now } else { next } + interval);
        1
    }

    pub fn status(&self, tick: u32, backlog: u32) -> WatchStatus {
        let live = self.live.unwrap_or_default();
        WatchStatus { live, tick, catching_up: self.catching_up, waiting: self.waiting, far_back: !live.over && !self.catching_up && backlog > FAR_BACK, at_edge: !live.over && !self.catching_up && backlog <= IN_HAND }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    /// A watched match on a clock of its own: turns come ten at a time, each second.
    struct Theatre {
        watching: Watching,
        now: Instant,
        known: u32,
        tick: u32,
        paused: bool,
        speed: u32,
        over: bool,
    }

    impl Theatre {
        fn new(from_start: bool, known: u32, over: bool) -> Self {
            let mut watching = Watching::new(from_start);
            watching.stands(Live { turn: known + 1_800, behind: 1_800, paused: false, over });
            Self { watching, now: Instant::now(), known, tick: 0, paused: false, speed: 1, over }
        }

        /// Runs for this long, with or without more turns coming; the longest it stood still.
        fn run(&mut self, ms: u32, turns_come: bool) -> u32 {
            let (mut longest, mut still) = (0, 0);
            for at in 1..=ms {
                self.now += MS;
                if turns_come && at % 1_000 == 0 {
                    self.known += 10;
                }
                let due = self.watching.due(self.now, self.known - self.tick, self.over, self.paused, self.speed);
                assert!(due <= self.known - self.tick, "it runs no turn that has not come");
                self.tick += due;
                still = if due > 0 { 0 } else { still + 1 };
                longest = longest.max(still);
            }
            longest
        }
    }

    #[test]
    fn a_watcher_gets_to_the_latest_there_is_and_then_plays_evenly() {
        let mut show = Theatre::new(false, 9_000, false);
        show.run(500, true);
        assert!((9_000 - IN_HAND..9_000 - IN_HAND + 5).contains(&show.tick), "at once, but for a few turns in hand: {}", show.tick);
        assert!(!show.watching.status(show.tick, 0).catching_up);
        let longest = show.run(60_000, true);
        assert!(longest <= 100, "it stood still for {longest} ms");
        assert!((9_580..=9_600).contains(&show.tick), "{}", show.tick);
    }

    #[test]
    fn one_who_comes_as_a_match_begins_waits_and_then_plays_evenly() {
        let mut show = Theatre::new(false, 0, false);
        show.run(5_000, false);
        assert!(show.watching.status(0, 0).waiting);
        show.run(3_000, true);
        assert!(show.tick > 0);
        let longest = show.run(60_000, true);
        assert!(longest <= 100, "it stood still for {longest} ms");
    }

    #[test]
    fn a_match_that_waits_for_a_player_goes_on_evenly_afterwards() {
        let mut show = Theatre::new(false, 500, false);
        show.run(30_000, false);
        assert_eq!((show.tick, show.watching.status(500, 0).waiting), (500, true), "it has played all there was");
        show.run(4_000, true);
        assert!(show.run(30_000, true) <= 100);
    }

    #[test]
    fn a_match_that_is_over_plays_from_its_start_to_its_end() {
        let mut show = Theatre::new(false, 300, true);
        show.run(10_000, false);
        assert!((99..=101).contains(&show.tick), "{}", show.tick);
        show.speed = 4;
        show.run(10_000, false);
        assert_eq!(show.tick, 300, "to its very last turn");
        assert!(!show.watching.status(300, 0).waiting);
    }

    #[test]
    fn a_watcher_can_stop_go_faster_and_catch_up_again() {
        let mut show = Theatre::new(true, 3_000, false);
        show.run(10_000, true);
        assert!((99..=101).contains(&show.tick), "from the start, as asked");
        show.paused = true;
        show.run(10_000, true);
        assert!((99..=101).contains(&show.tick));
        show.paused = false;
        show.speed = 16;
        show.run(10_000, true);
        assert!((1_650..=1_702).contains(&show.tick), "{}", show.tick);
        assert!(show.watching.status(show.tick, show.known - show.tick).far_back);
        show.watching.catch_up();
        show.run(500, true);
        assert!((show.known - IN_HAND..show.known).contains(&show.tick), "{} of {}", show.tick, show.known);
        // Still set to 16, it goes no faster than the turns come, and so never runs out of them.
        assert!(show.run(30_000, true) <= 100);
    }

    #[test]
    fn a_world_that_is_not_the_players_is_noticed() {
        let mut world = crate::sim::scenario::skirmish(1).world;
        for _ in 0..3 {
            world.advance_tick(&[]);
        }
        let mut watching = Watching::new(false);
        watching.told(vec![(1, "passed".into()), (3, world.compute_checksum().to_string()), (4, "another".into())]);
        assert!(watching.is_same(&world));
        world.advance_tick(&[]);
        assert!(!watching.is_same(&world));
        world.advance_tick(&[]);
        assert!(watching.is_same(&world), "nothing is known of this one");
    }
}
