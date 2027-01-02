//! An online match handed from the browser's page to the simulation's worker (`sim_worker`), so that
//! its ticks take no time from the page's frames, and what the two tell each other after that.
//!
//! The page opened the WebSocket, and a socket cannot move to a worker, so it stays the page's: the
//! page hands on every message as it comes, and sends what the worker gives it. A new connection,
//! after a drop, is the worker's own.
//!
//! Moments are told as how long ago they were, since the two threads' clocks differ.
#![allow(clippy::disallowed_types)]

use std::time::Duration;

use serde::{Deserialize, Serialize};
use web_time::Instant;

use super::link::{Link, LinkState};
use super::lockstep::{Awaited, Desync, Lockstep, LockstepState, OnlineStatus};
use super::protocol::{PlayerInfo, RatingChange, SlowPlayer, WaitReason};
use super::socket::Socket;
use super::talk::{Heard, Said};
use super::watch::WatchStatus;
use super::OnlineMatch;
use crate::sim::components::PlayerId;

/// A match that has started and not run a tick.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Handover {
    link: LinkState,
    lockstep: LockstepState,
    /// JSON, as the relay sends them: fields left out of them cannot be left out of bytes.
    settings: String,
    match_id: String,
    player: PlayerId,
    status: SentStatus,
}

/// `OnlineStatus`, its moments as how long ago they were.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentStatus {
    players: Vec<PlayerInfo>,
    players_changed: Option<Duration>,
    desync: Option<Desync>,
    backlog: u32,
    ended: Option<String>,
    error: Option<String>,
    /// Who, their name, how much longer the match waits for them, and why.
    paused_for: Vec<(u8, String, Duration, WaitReason)>,
    slowed_for: Vec<SlowPlayer>,
    round_trip: Option<Duration>,
    reconnecting: Option<Duration>,
    rematch: Option<(String, Vec<u8>)>,
    rated: Vec<RatingChange>,
    watchers: u32,
    watchers_came: Option<Duration>,
    watch: Option<WatchStatus>,
}

impl SentStatus {
    pub fn of(status: &OnlineStatus) -> Self {
        let now = Instant::now();
        let ago = |at: Instant| now.saturating_duration_since(at);
        let OnlineStatus { players, players_changed, desync, backlog, ended, error, paused_for, slowed_for, round_trip, reconnecting, rematch, rated, watchers, watchers_came, watch } = status.clone();
        Self {
            players,
            players_changed: players_changed.map(ago),
            desync,
            backlog,
            ended,
            error,
            paused_for: paused_for.into_iter().map(|player| (player.slot, player.name, player.until.saturating_duration_since(now), player.why)).collect(),
            slowed_for,
            round_trip,
            reconnecting: reconnecting.map(ago),
            rematch,
            rated,
            watchers,
            watchers_came: watchers_came.map(ago),
            watch,
        }
    }

    pub fn read(self) -> OnlineStatus {
        let now = Instant::now();
        let at = |ago: Duration| now.checked_sub(ago).unwrap_or(now);
        let Self { players, players_changed, desync, backlog, ended, error, paused_for, slowed_for, round_trip, reconnecting, rematch, rated, watchers, watchers_came, watch } = self;
        OnlineStatus {
            players,
            players_changed: players_changed.map(at),
            desync,
            backlog,
            ended,
            error,
            paused_for: paused_for.into_iter().map(|(slot, name, left, why)| Awaited { slot, name, until: now + left, why }).collect(),
            slowed_for,
            round_trip,
            reconnecting: reconnecting.map(at),
            rematch,
            rated,
            watchers,
            watchers_came: watchers_came.map(at),
            watch,
        }
    }
}

/// From the page to the worker, once it has the match.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum PageSays {
    /// Someone watching wants the latest there is (`OnlineMatch::catch_up`).
    CatchUp,
    /// Came in on the page's socket.
    Heard(String),
    /// The page's socket closed, and why.
    Closed(String),
    /// Chat or a ping to send (`Talk::take_to_send`).
    Say { team: bool, said: Said },
    Rematch,
    /// The player leaves for good, and whether the page has told the relay itself.
    Leave { told: bool },
}

/// From the worker to the page.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum WorkerSays {
    /// To send on the page's socket.
    Send(String),
    /// The page's socket is no longer wanted.
    Close,
    Status(Box<SentStatus>),
    Heard(Vec<Heard>),
}

impl OnlineMatch {
    /// Takes the match apart for another thread to go on with, before its first tick: what it
    /// needs, and the socket, if it is open. What is already waiting to go to the relay goes now.
    pub fn hand_over(mut self) -> (Handover, Option<Socket>) {
        for message in self.lockstep.take_outbox() {
            self.link.send(&message);
        }
        self.talk.put_heard(std::mem::take(&mut self.lockstep.heard));
        let status = SentStatus::of(&self.lockstep.status);
        let (link, socket) = self.link.hand_over();
        let settings = serde_json::to_string(&self.settings).expect("settings serialize");
        (Handover { link, lockstep: self.lockstep.hand_over(), settings, match_id: self.match_id, player: self.player, status }, socket)
    }

    /// The match again, on this thread.
    pub fn take_over(handover: Handover, socket: Option<Socket>) -> Result<Self, String> {
        let Handover { link, lockstep, settings, match_id, player, status } = handover;
        Ok(Self {
            link: Link::take_over(link, socket),
            lockstep: Lockstep::take_over(lockstep, status.read()),
            settings: serde_json::from_str(&settings).map_err(|error| error.to_string())?,
            match_id,
            player,
            status: std::sync::Arc::default(),
            unheard: std::collections::VecDeque::new(),
            given: 0,
            rematch_wanted: std::sync::Arc::default(),
            talk: super::talk::Talk::default(),
        })
    }

    /// The relay has been told that this player is leaving.
    pub fn left(&mut self) {
        self.link.left();
    }

    /// Has these shown to and by the interface in place of its own: the switches and state of the
    /// match it was handed over from.
    pub fn show_through(&mut self, shown: &Shown) {
        self.status = std::sync::Arc::clone(&shown.status);
        self.rematch_wanted = std::sync::Arc::clone(&shown.rematch);
        self.talk = shown.talk.clone();
    }

    /// What the interface holds of this match.
    pub fn shown(&self) -> Shown {
        Shown { status: self.status(), rematch: self.rematch_switch(), talk: self.talk() }
    }
}

/// What the interface holds of a match (`OnlineMatch::status` and the rest), wherever it runs.
#[derive(Clone)]
pub struct Shown {
    pub status: std::sync::Arc<std::sync::Mutex<OnlineStatus>>,
    pub rematch: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub talk: super::talk::Talk,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::commands::{PlayerCommand, SimCommand};
    use crate::sim::components::SimId;
    use crate::sim_worker::{decode, encode, FromWorker, ToWorker};

    /// A match that has started, with two turns in, and no connection.
    fn started() -> OnlineMatch {
        let mut lockstep = Lockstep::new(100, 7);
        let stop = PlayerCommand { player: PlayerId(0), command: SimCommand::Stop { units: vec![SimId(999_999)] } };
        for message in [
            r#"{"t":"players","players":[{"slot":0,"name":"Ann","faction":"garrison","connected":true},{"slot":1,"name":"Ben","connected":true,"ai":true,"computer":{"level":"hard","strategy":"random"}}]}"#.to_string(),
            r#"{"t":"turn","turn":0,"commands":[]}"#.to_string(),
            format!(r#"{{"t":"turn","turn":1,"commands":[{}]}}"#, serde_json::to_string(&stop).unwrap()),
            r#"{"t":"paused","waiting":[{"slot":1,"name":"Ben","seconds_left":42,"why":"behind"}]}"#.to_string(),
            r#"{"t":"chat","slot":1,"team":false,"text":"hello"}"#.to_string(),
        ] {
            lockstep.receive(serde_json::from_str(&message).unwrap());
        }
        let link = LinkState { server: "http://localhost".into(), name: "Ann".into(), faction: None, version: "1".into(), match_id: Some("abc".into()), watch: None, token: Some("secret".into()), keep_trying: Duration::from_secs(600) };
        // None of what these settings leave out of their JSON may shift what comes after them.
        let settings = serde_json::from_str(r#"{"seed":7,"map":{"Bundled":{"name":"saltreach"}},"per_team":1,"fog":true,"version":"1"}"#);
        OnlineMatch {
            link: Link::take_over(link, None),
            lockstep,
            settings: settings.unwrap(),
            match_id: "abc".into(),
            player: PlayerId(0),
            status: std::sync::Arc::default(),
            unheard: std::collections::VecDeque::new(),
            given: 0,
            rematch_wanted: std::sync::Arc::default(),
            talk: crate::net::talk::Talk::default(),
        }
    }

    #[test]
    fn a_match_handed_over_goes_on_as_it_would_have() {
        let mut here = started();
        let given = started();
        let shown = given.shown();
        let (handover, socket) = given.hand_over();
        assert!(socket.is_none(), "it had none open");
        assert_eq!(shown.talk.take_heard().len(), 1, "what was said before is the page's to show");

        let message = ToWorker::StartOnline { handover: Box::new(handover.clone()), open: false, viewer: None, checksum: 5 };
        let Ok(ToWorker::StartOnline { handover: read, checksum: 5, .. }) = decode(&encode(&message)) else { panic!("reads as it was written") };
        assert_eq!(*read, handover);

        let mut there = OnlineMatch::take_over(*read, None).unwrap();
        assert_eq!((there.name(), there.seat(), &there.settings), (here.name(), here.seat(), &here.settings));
        let mut world = here.scenario().unwrap().world;
        assert_eq!(there.scenario().unwrap().world.compute_checksum(), world.compute_checksum(), "the same factions and all");
        assert_eq!(there.lockstep.backlog(0), 2);
        for _ in 0..3 {
            let commands = here.lockstep.next_tick(&world, &[]);
            assert_eq!(there.lockstep.next_tick(&world, &[]), commands);
            world.advance_tick(&commands.unwrap_or_default());
        }
    }

    /// The relay sends a watcher all of a match that is over at once and hangs up, which may be before
    /// the worker has it.
    #[test]
    fn a_match_that_is_over_does_not_wait_for_its_connection() {
        let mut given = started();
        given.lockstep.receive(serde_json::from_str(r#"{"t":"ended","reason":"it was decided"}"#).unwrap());
        let mut there = OnlineMatch::take_over(given.hand_over().0, None).unwrap();
        there.poll(&there.scenario().unwrap().world);
        let status = there.status();
        let status = status.lock().unwrap();
        assert_eq!((status.reconnecting, status.ended.as_deref()), (None, Some("it was decided")));
    }

    #[test]
    fn the_status_reads_as_it_was_written() {
        let mut status = started().lockstep.status;
        let now = Instant::now();
        status.desync = Some(Desync { tick: 300, ..status.desync.unwrap_or(Desync { tick: 0, lasting: true }) });
        status.reconnecting = now.checked_sub(Duration::from_secs(3));
        status.round_trip = Some(Duration::from_millis(80));
        status.rematch = Some(("def".into(), vec![1]));
        status.rated = vec![RatingChange { slot: 1, before: 1500, after: 1488 }];
        let bytes = encode(&FromWorker::Online(WorkerSays::Status(Box::new(SentStatus::of(&status)))));
        let Ok(FromWorker::Online(WorkerSays::Status(sent))) = decode(&bytes) else { panic!("reads as it was written") };
        let read = sent.read();
        let near = |a: Instant, b: Instant| a.max(b).duration_since(a.min(b)) < Duration::from_millis(500);
        assert!(near(read.reconnecting.unwrap(), status.reconnecting.unwrap()));
        assert!(near(read.paused_for[0].until, status.paused_for[0].until));
        assert_eq!((read.paused_for[0].slot, read.paused_for[0].why), (1, WaitReason::Behind));
        // The rest is the same but for those moments.
        let moments = |status: &OnlineStatus| OnlineStatus { reconnecting: None, players_changed: None, paused_for: Vec::new(), ..status.clone() };
        assert_eq!(moments(&read), moments(&status));
    }
}
