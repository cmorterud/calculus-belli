//! Online play: lockstep through a relay (server/, a Cloudflare Worker). Every player's
//! machine runs the whole match; the relay only gathers each 100 ms turn's commands and sends
//! them to everyone, who all apply them on the same tick. The plan is in docs/online-play.md.
//!
//! This is presentation code, like the driver: it handles sockets and wall-clock waits, and
//! hands the simulation nothing but whole turns of commands.
#![allow(clippy::disallowed_types)]

#[cfg(any(test, target_arch = "wasm32"))]
pub mod handover;
mod link;
pub mod lockstep;
pub mod protocol;
pub mod socket;
pub mod talk;
#[cfg(target_arch = "wasm32")]
pub mod ticker;
pub mod watch;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use web_time::Instant;

use link::{Link, News, Playing};
use lockstep::{Lockstep, OnlineStatus};
use watch::Watching;
use protocol::{build_version, ClientMessage, MatchSettings, PlayerInfo, RawTurn, ServerMessage};

use crate::sim::commands::SimCommand;
use crate::sim::components::{PlayerId, Team};
use crate::sim::scenario::Scenario;
use crate::sim::world::SimWorld;

/// How to get into a match.
#[derive(Clone, Debug)]
pub enum Join {
    /// Make a new one with these settings, and wait for someone to join it.
    Host(MatchSettings),
    /// Join the match with this id.
    Match(String),
    /// Watch it, a few minutes behind its players (`watch`): from the latest that may be seen, or
    /// from its start.
    Watch { id: String, from_start: bool },
}

/// What it takes to sit in this player's seat again: from a new connection after a drop, or
/// after the game restarts, if whoever runs it saves this (the relay hands out the token).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    pub server: String,
    pub match_id: String,
    pub token: String,
}

/// A match that has started: the connection, the lockstep state, and who this player is.
pub struct OnlineMatch {
    link: Link,
    lockstep: Lockstep,
    pub settings: MatchSettings,
    pub match_id: String,
    pub player: PlayerId,
    /// Shared with whoever shows the connection's state to the player.
    status: Arc<Mutex<OnlineStatus>>,
    /// This player's orders that have not come back in a turn yet, to send again if the
    /// connection drops: each with its number and when it was given.
    unheard: VecDeque<(u32, Instant, SimCommand)>,
    /// How many orders this player has given.
    given: u32,
    /// Set by whoever shows the match's end, to ask the relay for a rematch.
    rematch_wanted: Arc<AtomicBool>,
    /// Chat and pings, shared with whoever shows them.
    talk: talk::Talk,
}

/// How long a connection lost during a match is tried again before the match is given up for
/// lost. The relay pauses the match for a minute and then plays on with the AI in this player's
/// place, so coming back later still catches up and takes over again.
const RECONNECT_FOR: Duration = Duration::from_secs(600);
/// Orders given longer ago than this are not sent again after a drop: the battle has moved on.
const ORDER_LIFE: Duration = Duration::from_secs(20);
/// The most JSON in one message of orders. The relay takes 64 KiB.
const ORDERS_BYTES: usize = 32 * 1024;

/// What a connection reports while it waits for a match to start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Waiting {
    /// The match exists and has this id, for others to join with: who is in it so far (this
    /// player in `slot`), what it is played on, the countdown to the start, if one runs, and
    /// whether the connection is lost and being opened again.
    Joined { match_id: String, slot: u8, players: Vec<PlayerInfo>, settings: Box<MatchSettings>, countdown: Option<u32>, reconnecting: bool },
}

/// A connection that has not yet seen the match start.
pub struct Connecting {
    link: Link,
    slot: Option<u8>,
    early: Vec<ServerMessage>,
    /// None until the relay's welcome.
    settings: Option<Box<MatchSettings>>,
    players: Vec<PlayerInfo>,
    countdown: Option<u32>,
    /// Whether the connection was lost when last told.
    reconnecting: bool,
    /// Ready or not, to tell the relay once it has seated this player.
    ready: Option<bool>,
    /// The faction picked in the waiting room, once one is, to tell it the same way.
    picked: Option<String>,
}

/// The relay's WebSocket address for a join, from its base address (`https://…` or `http://…`).
fn socket_url(server: &str, join: &Join) -> String {
    let base = server.trim_end_matches('/').replacen("https://", "wss://", 1).replacen("http://", "ws://", 1);
    match join {
        Join::Host(settings) => {
            let settings = serde_json::to_string(settings).expect("settings serialize");
            format!("{base}/api/host?settings={}", percent_encode(&settings))
        }
        Join::Match(id) => format!("{base}/api/matches/{}/ws", id.trim().to_lowercase()),
        Join::Watch { id, .. } => format!("{base}/api/matches/{}/watch", id.trim().to_lowercase()),
    }
}

fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

impl Connecting {
    /// Opens the connection and says hello. `faction` is the id of the one to play, the Garrison
    /// Corps unless given; `units_hash` is this build's unit data; `token`, from a saved `Seat`,
    /// takes that seat in a match again, with its faction, instead of a new one.
    pub fn start(server: &str, join: &Join, name: &str, faction: Option<&str>, units_hash: u64, token: Option<String>) -> Result<Self, String> {
        let link = Link::open(server, join, name, faction, build_version(units_hash), token)?;
        Ok(Self { link, slot: None, early: Vec::new(), settings: None, players: Vec::new(), countdown: None, reconnecting: false, ready: None, picked: None })
    }

    /// Tells the relay this player is ready to start, or no longer is: now, or as soon as it
    /// has given them a seat.
    pub fn set_ready(&mut self, ready: bool) {
        self.ready = Some(ready);
        if self.slot.is_some() {
            self.link.send(&ClientMessage::Ready { ready });
        }
    }

    /// Picks the faction to play, by its id. The relay takes a player who changes theirs for not
    /// ready, so say whether they are after it.
    pub fn set_faction(&mut self, faction: &str) {
        self.picked = Some(faction.to_string());
        self.link.faction.clone_from(&self.picked);
        if self.slot.is_some() {
            self.link.send(&ClientMessage::Faction { faction: faction.to_string() });
        }
    }

    /// Sends a message the page's lobby wrote (server/src/protocol.ts, `setup` and `move`), once this
    /// player has a seat. Whether it went.
    pub fn send_text(&self, text: String) -> bool {
        self.slot.is_some() && self.link.send_text(text)
    }

    /// Whether the relay takes this player for ready, as last heard or asked.
    pub fn is_ready(&self) -> bool {
        self.ready == Some(true)
    }

    fn news(&self) -> Option<Waiting> {
        Some(Waiting::Joined { match_id: self.link.match_id.clone()?, slot: self.slot?, players: self.players.clone(), settings: self.settings.clone()?, countdown: self.countdown, reconnecting: self.reconnecting })
    }

    /// This player's seat, once the relay has given them one.
    pub fn seat(&self) -> Option<Seat> {
        self.link.seat()
    }

    /// Reads what has come in: the started match once it starts, or this connection back
    /// with how the wait is going. An error ends the wait; a lost connection does not, but is
    /// opened again.
    pub fn poll(mut self) -> Result<Step, String> {
        let mut progress = None;
        let mut incoming = self.link.poll(Playing::default()).into_iter();
        while let Some(next) = incoming.next() {
            let message = match next {
                News::Message(message) => message,
                News::Gone(why) => return Err(why),
            };
            match message {
                ServerMessage::Error { message } => return Err(message),
                ServerMessage::Ended { reason } => return Err(format!("the match ended: {reason}")),
                ServerMessage::Welcome { slot, settings, players, .. } => {
                    self.settings = Some(Box::new(settings));
                    self.slot = Some(slot);
                    self.players = players;
                    progress = self.news();
                    // Before `ready`, which picking another faction undoes.
                    if let Some(faction) = self.picked.clone() {
                        self.link.send(&ClientMessage::Faction { faction });
                    }
                    if let Some(ready) = self.ready {
                        self.link.send(&ClientMessage::Ready { ready });
                    }
                }
                ServerMessage::Players { players } => {
                    self.players = players;
                    // The relay may have made this player not ready, by a change of the host's.
                    self.ready = self.players.iter().find(|player| Some(player.slot) == self.slot).map(|player| player.ready).or(self.ready);
                    progress = self.news();
                }
                ServerMessage::Setup { settings } => {
                    self.settings = Some(Box::new(settings));
                    progress = self.news();
                }
                ServerMessage::Seated { slot } => self.slot = Some(slot),
                ServerMessage::Countdown { seconds } => {
                    self.countdown = seconds;
                    progress = self.news();
                }
                ServerMessage::Start { settings, players, hash_every, .. } => {
                    let (Some(match_id), Some(slot)) = (self.link.match_id.clone(), self.slot) else { return Err("the match started before it said who this player is".into()) };
                    let mut lockstep = Lockstep::new(hash_every, settings.seed);
                    lockstep.watching = self.link.watch.map(Watching::new);
                    lockstep.receive(ServerMessage::Players { players });
                    for message in self.early.drain(..) {
                        lockstep.receive(message);
                    }
                    // Turns can follow the start in the same read.
                    for rest in incoming {
                        match rest {
                            News::Message(message) => lockstep.receive(message),
                            News::Gone(why) => lockstep.status.ended = lockstep.status.ended.take().or(Some(why)),
                        }
                    }
                    self.link.keep_trying = RECONNECT_FOR;
                    let online = OnlineMatch {
                        link: self.link,
                        lockstep,
                        settings,
                        match_id,
                        player: PlayerId(slot),
                        status: Arc::default(),
                        unheard: VecDeque::new(),
                        given: 0,
                        rematch_wanted: Arc::default(),
                        talk: talk::Talk::default(),
                    };
                    return Ok(Step::Started(Box::new(online)));
                }
                other => self.early.push(other),
            }
        }
        if self.link.lost_since().is_some() != self.reconnecting {
            self.reconnecting = !self.reconnecting;
            progress = self.news();
        }
        Ok(Step::Waiting(self, progress))
    }
}

/// Where a wait for a match to start has got to.
// Waiting is the common case, handed back by value every poll; the match itself is boxed.
#[allow(clippy::large_enum_variant)]
pub enum Step {
    Started(Box<OnlineMatch>),
    /// Still waiting; with news, if there is any.
    Waiting(Connecting, Option<Waiting>),
}

impl OnlineMatch {
    /// The match's world, as every player builds it from the same settings and the factions the
    /// players picked, which the relay settles as the match starts.
    pub fn scenario(&self) -> Result<Scenario, String> {
        let source = self.settings.map.resolve_at(self.settings.per_team, &self.settings.starts)?;
        let scenario = source.scenario(self.settings.seed).with_fog_of_war(self.settings.fog);
        let mut factions = scenario.world.factions.clone();
        for player in &self.lockstep.status.players {
            if let (Some(faction), Some(picked)) = (factions.get_mut(usize::from(player.slot)), scenario.world.blueprints.find_faction(&player.faction)) {
                *faction = picked;
            }
        }
        Ok(scenario.with_player_factions(&factions))
    }

    /// What the interface shows of `world`: this player's own view, or everything for no viewer.
    pub fn view(&self, world: &SimWorld, viewer: Option<Team>) -> crate::sim::world::SimSnapshot {
        if !self.is_watched() && viewer == Some(self.team(world)) { world.snapshot_for_player(self.player) } else { world.snapshot_for(viewer) }
    }

    /// Whether this is someone watching the match, who has no seat in it.
    pub const fn is_watched(&self) -> bool {
        self.lockstep.watching.is_some()
    }

    /// How many ticks to run now, for someone watching: when they run is theirs to say. Nothing for
    /// a player, whose game keeps up with the relay.
    pub fn watched_ticks(&mut self, world: &SimWorld, paused: bool, speed: u32) -> Option<u32> {
        // What is there once somebody has won stays on the screen.
        let backlog = if world.match_result.is_some() { 0 } else { self.lockstep.backlog(world.current_tick) };
        let over = self.is_over() || world.match_result.is_some();
        self.lockstep.watching.as_mut().map(|watching| watching.due(Instant::now(), backlog, over, paused, speed))
    }

    /// Goes to the latest there is of a match being watched.
    pub fn catch_up(&mut self) {
        if let Some(watching) = &mut self.lockstep.watching {
            watching.catch_up();
        }
    }

    /// This player's team in `world`.
    pub fn team(&self, world: &SimWorld) -> Team {
        world.players.get(self.player.index()).copied().unwrap_or(Team::Blue)
    }

    /// A handle on the connection's state, for showing it.
    pub fn status(&self) -> Arc<Mutex<OnlineStatus>> {
        Arc::clone(&self.status)
    }

    /// What its players are called, in the order of their seats.
    pub fn player_names(&self, seats: usize) -> Vec<String> {
        (0..seats).map(|slot| self.lockstep.status.players.iter().find(|player| usize::from(player.slot) == slot).map_or_else(|| format!("Player {}", slot + 1), |player| player.name.clone())).collect()
    }

    /// The name this player plays under.
    pub fn name(&self) -> &str {
        &self.link.name
    }

    /// This player's seat, to come back to the match after the game restarts.
    pub fn seat(&self) -> Seat {
        self.link.seat().expect("a player in a match has a seat")
    }

    /// A switch that asks the relay for a rematch when set: the same players and map, sides
    /// swapped. The relay's answer shows in the status (`OnlineStatus::rematch`).
    pub fn rematch_switch(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.rematch_wanted)
    }

    /// A handle on the match's chat and pings.
    pub fn talk(&self) -> talk::Talk {
        self.talk.clone()
    }

    /// Reads what has come in and sends what is waiting. A lost connection is opened again
    /// here; the relay then sends the turns missed meanwhile, and this player's latest orders go
    /// again. Call `go_back` after it.
    pub fn poll(&mut self, world: &SimWorld) {
        if self.is_over() {
            return self.show_status(world);
        }
        let out = world.match_result.is_some() || world.eliminated.get(self.player.index()).copied().unwrap_or(false);
        let was_lost = self.link.lost_since().is_some();
        let playing = Playing { known: self.lockstep.known_until(), tick: Some(world.current_tick), out, result: world.match_result.map(Into::into) };
        for news in self.link.poll(playing) {
            match news {
                News::Message(message) => {
                    match &message {
                        ServerMessage::Turn(turn) => self.came_back(turn),
                        ServerMessage::Catchup { turns, .. } => turns.iter().for_each(|turn| self.came_back(turn)),
                        _ => {}
                    }
                    self.lockstep.receive(message);
                }
                News::Gone(why) => self.lockstep.status.ended = self.lockstep.status.ended.take().or(Some(why)),
            }
        }
        while self.unheard.front().is_some_and(|(_, given, _)| given.elapsed() > ORDER_LIFE) {
            self.unheard.pop_front();
        }
        let is_lost = self.link.lost_since().is_some();
        if was_lost && !is_lost {
            self.send_unheard(self.unheard.front().map_or(self.given, |&(seq, ..)| seq));
        }
        if self.rematch_wanted.swap(false, Ordering::Relaxed) {
            self.lockstep.send(ClientMessage::Rematch);
        }
        for message in self.talk.exchange(&mut self.lockstep.heard) {
            self.lockstep.send(message);
        }
        for message in self.lockstep.take_outbox() {
            match message {
                // The relay sends the log with its welcome, and has gone on from these ticks.
                ClientMessage::Hash { .. } | ClientMessage::Log { .. } if is_lost => {}
                message if is_lost => self.lockstep.send(message),
                message => self.link.send(&message),
            }
        }
        self.show_status(world);
    }

    fn show_status(&mut self, world: &SimWorld) {
        let backlog = self.lockstep.backlog(world.current_tick);
        let over = self.is_over();
        let status = &mut self.lockstep.status;
        status.backlog = backlog;
        status.watch = self.lockstep.watching.as_ref().map(|watching| watching.status(world.current_tick, backlog));
        // Once it is over the relay may hang up, and nothing is opened again.
        status.reconnecting = self.link.lost_since().filter(|_| !over);
        status.round_trip = self.link.round_trip();
        if let Ok(mut shown) = self.status.lock() {
            if *shown != *status {
                shown.clone_from(status);
            }
        }
    }

    /// After a mismatch, the world to play on from in place of the driver's (`Lockstep::go_back`).
    pub fn go_back(&mut self) -> Option<SimWorld> {
        self.lockstep.go_back()
    }

    /// Sends this player's orders, for the next turn the relay closes, or once the connection is
    /// back, if that is soon.
    pub fn send(&mut self, commands: Vec<SimCommand>) {
        if commands.is_empty() || self.is_over() {
            return;
        }
        let (first, now) = (self.given, Instant::now());
        for command in commands {
            self.unheard.push_back((self.given, now, command));
            self.given += 1;
        }
        self.send_unheard(first);
    }

    /// Sends the orders not heard back of, from number `first` on, in messages the relay takes.
    fn send_unheard(&self, first: u32) {
        let (mut seq, mut batch, mut size) = (first, Vec::new(), 0);
        for (number, _, command) in self.unheard.iter().filter(|(number, ..)| *number >= first) {
            let length = serde_json::to_string(command).map_or(0, |text| text.len());
            if !batch.is_empty() && size + length > ORDERS_BYTES {
                self.link.send(&ClientMessage::Orders { commands: std::mem::take(&mut batch), seq });
                (seq, size) = (*number, 0);
            }
            batch.push(command.clone());
            size += length;
        }
        if !batch.is_empty() {
            self.link.send(&ClientMessage::Orders { commands: batch, seq });
        }
    }

    /// Notes which of this player's orders a turn holds: they come in the order they were sent.
    fn came_back(&mut self, turn: &RawTurn) {
        if self.unheard.is_empty() || turn.turn < self.lockstep.known_until() {
            return;
        }
        for given in turn.read().into_iter().filter(|given| given.player == self.player) {
            if let Some(at) = self.unheard.iter().position(|(.., command)| *command == given.command) {
                self.unheard.drain(..=at);
            }
        }
    }

    /// The next tick's commands, if its turn has come (`Lockstep::next_tick`).
    pub fn next_tick(&mut self, world: &SimWorld, opening: &[SimCommand]) -> Option<Vec<SimCommand>> {
        self.lockstep.next_tick(world, opening)
    }

    /// After each tick.
    pub fn ran(&mut self, world: &SimWorld) {
        self.lockstep.ran(world);
    }

    /// Turns waiting to run, with the world at `tick`.
    pub fn backlog(&self, tick: u32) -> u32 {
        self.lockstep.backlog(tick)
    }

    pub fn is_over(&self) -> bool {
        self.lockstep.status.ended.is_some()
    }

    /// Tells the relay this player is leaving for good.
    pub fn leave(&mut self) {
        self.link.leave();
    }

    /// Drops the connection as a network failure would, and tries again only after `away`.
    /// For tests of coming back.
    #[doc(hidden)]
    pub fn drop_connection_for(&mut self, away: Duration) {
        self.link.drop_for(away);
    }
}

/// Waits, blocking, for a match to start, printing how it goes. For the desktop, before the
/// window opens.
#[cfg(not(target_arch = "wasm32"))]
pub fn connect_and_wait(server: &str, join: &Join, name: &str, faction: Option<&str>, units_hash: u64, token: Option<String>) -> Result<OnlineMatch, String> {
    let mut connecting = Connecting::start(server, join, name, faction, units_hash, token)?;
    // Starting the game from the command line is being ready.
    connecting.set_ready(true);
    let mut last = None;
    loop {
        connecting = match connecting.poll()? {
            Step::Started(online) => return Ok(*online),
            Step::Waiting(mut connecting, Some(news)) => {
                // The host changed something, which makes nobody ready; there is nobody to ask here.
                if !connecting.is_ready() {
                    connecting.set_ready(true);
                }
                if last.as_ref() != Some(&news) {
                    let Waiting::Joined { match_id, players, settings, countdown, reconnecting, .. } = &news;
                    let capacity = settings.seats();
                    if *reconnecting {
                        println!("lost the connection to the relay: trying again");
                    }
                    let names: Vec<&str> = players.iter().map(|player| player.name.as_str()).collect();
                    let starting = countdown.map(|seconds| format!("; starting in {seconds} s")).unwrap_or_default();
                    println!("online match {match_id}: {} of {capacity} players ({}){starting}; others join with --online {server} --join {match_id}", players.len(), names.join(", "));
                    last = Some(news);
                }
                connecting
            }
            Step::Waiting(connecting, None) => {
                std::thread::sleep(std::time::Duration::from_millis(20));
                connecting
            }
        };
    }
}
