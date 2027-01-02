//! One player's connection to a match on the relay, kept open: it says hello, pings every
//! second, notices when nothing comes back, and opens a new connection when one is lost, asking
//! for the same seat. Both the waiting room (`Connecting`) and the match (`OnlineMatch`) use it.

#![allow(clippy::disallowed_types)]

use std::time::Duration;

use web_time::Instant;

use super::protocol::{ClientMessage, SaidResult, ServerMessage, PROTOCOL};
use super::socket::{Incoming, Socket};
use super::watch::{WATCH_PING, WATCH_PING_EVERY};
use super::{socket_url, Join, Seat};

/// How often it pings. The relay takes a player for gone after 5 s without (`SILENT_MS`).
const PING_EVERY: Duration = Duration::from_secs(1);
/// With nothing from the relay for this long, not even an answer to a ping, the connection is
/// lost, though nothing has closed it: a network that drops out says nothing at all.
const SILENT_FOR: Duration = Duration::from_secs(6);
/// The same for someone watching, who pings less often.
const WATCHER_SILENT_FOR: Duration = Duration::from_secs(12);
/// After the game itself has stood still, as a laptop asleep or a page in the background does,
/// what came in meanwhile gets this long to be read.
const WAKING: Duration = Duration::from_secs(2);

/// What the relay wants to know of the game with each ping.
#[derive(Copy, Clone, Debug, Default)]
pub struct Playing {
    /// The first turn it lacks, to be sent the rest after a drop.
    pub known: u32,
    /// How far it has played, once the match runs.
    pub tick: Option<u32>,
    /// This player's part in the match is over.
    pub out: bool,
    /// How the match came out, once it has.
    pub result: Option<SaidResult>,
}

// Most are messages, and few wait at a time.
#[allow(clippy::large_enum_variant)]
pub enum News {
    Message(ServerMessage),
    /// The connection is gone for good, and why.
    Gone(String),
}

/// Getting a lost connection back.
struct Reconnect {
    since: Instant,
    attempts: u32,
    next_try: Instant,
}

pub struct Link {
    server: String,
    pub name: String,
    /// The faction this player asks for if the relay gives them a new seat.
    pub faction: Option<String>,
    version: String,
    pub match_id: Option<String>,
    /// The match is only watched (`Join::Watch`), and whether from its start.
    pub(super) watch: Option<bool>,
    token: Option<String>,
    /// None while the connection is lost and a new one is not yet open.
    socket: Option<Socket>,
    /// While the connection is lost, until the relay's welcome on a new one.
    reconnect: Option<Reconnect>,
    /// How long a lost connection is tried again before it is given up.
    pub keep_trying: Duration,
    /// Set once this player has said they are leaving: a closed connection is then the end.
    leaving: bool,
    heard: Instant,
    polled: Instant,
    /// The last ping sent: its number and when, and whether it has been answered.
    ping: (u32, Instant, bool),
    /// The result has been sent.
    told_result: bool,
    round_trip: Option<Duration>,
}

/// A connection as another thread goes on with it (`Link::hand_over`).
#[cfg(any(test, target_arch = "wasm32"))]
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LinkState {
    pub(super) server: String,
    pub(super) name: String,
    pub(super) faction: Option<String>,
    pub(super) version: String,
    pub(super) match_id: Option<String>,
    pub(super) watch: Option<bool>,
    pub(super) token: Option<String>,
    pub(super) keep_trying: Duration,
}

/// The wait before each new try: none at first, then doubling to every few seconds.
fn reconnect_delay(attempts: u32) -> Duration {
    match attempts {
        0 => Duration::ZERO,
        _ => Duration::from_millis((250u64 << attempts.min(5)).min(5_000)),
    }
}

impl Link {
    /// Opens the connection and says hello. `token` takes a seat in the match again.
    pub fn open(server: &str, join: &Join, name: &str, faction: Option<&str>, version: String, token: Option<String>) -> Result<Self, String> {
        let now = Instant::now();
        let mut link = Self {
            server: server.to_string(),
            name: name.to_string(),
            faction: faction.map(str::to_string),
            version,
            match_id: None,
            watch: if let Join::Watch { from_start, .. } = join { Some(*from_start) } else { None },
            token,
            socket: None,
            reconnect: None,
            keep_trying: Duration::from_secs(30),
            leaving: false,
            heard: now,
            polled: now,
            ping: (0, now, true),
            told_result: false,
            round_trip: None,
        };
        link.connect(join, 0)?;
        Ok(link)
    }

    fn connect(&mut self, join: &Join, known: u32) -> Result<(), String> {
        let socket = Socket::connect(&socket_url(&self.server, join))?;
        let hello = ClientMessage::Hello { protocol: PROTOCOL, version: self.version.clone(), name: self.name.clone(), faction: self.faction.clone(), token: self.token.clone(), from: known, lobby: true };
        socket.send(serde_json::to_string(&hello).expect("hello serializes"));
        self.socket = Some(socket);
        self.heard = Instant::now();
        self.ping = (self.ping.0, self.heard, true);
        Ok(())
    }

    /// What another thread needs to go on with this connection, and its socket, if it is open.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn hand_over(self) -> (LinkState, Option<Socket>) {
        let state = LinkState { server: self.server, name: self.name, faction: self.faction, version: self.version, match_id: self.match_id, watch: self.watch, token: self.token, keep_trying: self.keep_trying };
        (state, self.socket.filter(|_| self.reconnect.is_none()))
    }

    /// Goes on with a connection from another thread. Without its socket, it is lost, and opened
    /// again.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn take_over(state: LinkState, socket: Option<Socket>) -> Self {
        let now = Instant::now();
        let LinkState { server, name, faction, version, match_id, watch, token, keep_trying } = state;
        let reconnect = socket.is_none().then_some(Reconnect { since: now, attempts: 0, next_try: now });
        Self { server, name, faction, version, match_id, watch, token, socket, reconnect, keep_trying, leaving: false, heard: now, polled: now, ping: (0, now, true), told_result: false, round_trip: None }
    }

    /// This player's seat, once the relay has given them one.
    pub fn seat(&self) -> Option<Seat> {
        Some(Seat { server: self.server.clone(), match_id: self.match_id.clone()?, token: self.token.clone()? })
    }

    /// Since when the connection has been lost, while it is.
    pub fn lost_since(&self) -> Option<Instant> {
        self.reconnect.as_ref().map(|reconnect| reconnect.since)
    }

    /// How long the relay takes to answer.
    pub const fn round_trip(&self) -> Option<Duration> {
        self.round_trip
    }

    /// Sends a message, if the connection is up.
    pub fn send(&self, message: &ClientMessage) {
        if let (Some(socket), None) = (&self.socket, &self.reconnect) {
            socket.send(serde_json::to_string(message).expect("messages serialize"));
        }
    }

    /// Sends a message the page wrote, if the connection is up. Whether it was.
    pub fn send_text(&self, text: String) -> bool {
        let up = self.reconnect.is_none().then_some(self.socket.as_ref()).flatten();
        up.map(|socket| socket.send(text)).is_some()
    }

    /// Says goodbye: the next close is the end.
    pub fn leave(&mut self) {
        self.left();
        self.send(&ClientMessage::Leave);
    }

    /// The goodbye has been said: the next close is the end.
    pub fn left(&mut self) {
        self.leaving = true;
    }

    /// Reads what has come in, pings when it is time, and gets a lost connection back.
    pub fn poll(&mut self, playing: Playing) -> Vec<News> {
        let mut news = Vec::new();
        let now = Instant::now();
        if now.duration_since(std::mem::replace(&mut self.polled, now)) > WAKING {
            self.heard = self.heard.max(now.checked_sub(SILENT_FOR - WAKING).unwrap_or(now));
        }
        self.try_again(playing.known, &mut news);
        for incoming in self.socket.as_ref().map(Socket::poll).unwrap_or_default() {
            let text = match incoming {
                Incoming::Text(text) => text,
                Incoming::Closed(why) => {
                    self.lost(why, &mut news);
                    break;
                }
            };
            self.heard = now;
            let Ok(message) = serde_json::from_str::<ServerMessage>(&text) else { continue };
            match &message {
                ServerMessage::Welcome { match_id, token, .. } => {
                    self.match_id = Some(match_id.clone());
                    self.token = Some(token.clone());
                    self.reconnect = None;
                }
                // Turned away (the match is over, say): no use trying again.
                ServerMessage::Error { message } if self.reconnect.is_some() => {
                    news.push(News::Gone(format!("cannot {} the match: {message}", if self.watch.is_some() { "go on watching" } else { "rejoin" })));
                    self.reconnect = None;
                    self.socket = None;
                    break;
                }
                ServerMessage::Pong { id } if *id == self.ping.0 && !self.ping.2 => {
                    let took = now.duration_since(self.ping.1);
                    self.ping.2 = true;
                    // Evened out over the last few, so that one slow answer does not count for much.
                    self.round_trip = Some(self.round_trip.map_or(took, |before| (before * 3 + took) / 4));
                }
                _ => {}
            }
            news.push(News::Message(message));
        }
        if self.socket.is_some() {
            let watched = self.watch.is_some();
            let (silent_for, ping_every) = if watched { (WATCHER_SILENT_FOR, WATCH_PING_EVERY) } else { (SILENT_FOR, PING_EVERY) };
            if now.saturating_duration_since(self.heard) > silent_for {
                self.lost("the relay stopped answering".into(), &mut news);
            } else if self.reconnect.is_none() && (now.duration_since(self.ping.1) >= ping_every || !watched && playing.result.is_some() && !self.told_result) {
                if watched {
                    self.ping = (u32::MAX, now, false);
                    self.send_text(WATCH_PING.into());
                    return news;
                }
                // The result goes at once: whoever has won may close the game the moment after.
                self.told_result = playing.result.is_some();
                self.ping = (self.ping.0.wrapping_add(1), now, false);
                self.send(&ClientMessage::Ping { id: self.ping.0, tick: playing.tick, out: playing.out, result: playing.result });
            }
        }
        news
    }

    /// The connection has closed: try again, unless this player left, was never let in, or the
    /// seat is now played from somewhere else.
    fn lost(&mut self, why: String, news: &mut Vec<News>) {
        self.socket = None;
        let now = Instant::now();
        let gone = if self.leaving {
            Some(format!("disconnected: {why}"))
        } else if why.contains("replaced") {
            Some("this seat is now played from another window".to_string())
        } else if self.seat().is_none() {
            Some(why.clone())
        } else {
            let reconnect = self.reconnect.get_or_insert(Reconnect { since: now, attempts: 0, next_try: now });
            reconnect.next_try = now + reconnect_delay(reconnect.attempts);
            reconnect.attempts += 1;
            (now.duration_since(reconnect.since) > self.keep_trying).then(|| format!("lost the connection to the relay: {why}"))
        };
        if let Some(gone) = gone {
            self.reconnect = None;
            news.push(News::Gone(gone));
        }
    }

    /// Opens a new connection when the next try is due, and asks for this player's seat back.
    fn try_again(&mut self, known: u32, news: &mut Vec<News>) {
        let Some(reconnect) = &self.reconnect else { return };
        if self.socket.is_some() || Instant::now() < reconnect.next_try {
            return;
        }
        let Some(match_id) = self.match_id.clone() else { return };
        let join = match self.watch {
            Some(from_start) => Join::Watch { id: match_id, from_start },
            None => Join::Match(match_id),
        };
        if let Err(why) = self.connect(&join, known) {
            self.lost(why, news);
        }
    }

    /// Drops the connection as a network failure would, and tries again only after `away`.
    pub fn drop_for(&mut self, away: Duration) {
        self.lost("dropped by a test".into(), &mut Vec::new());
        if let Some(reconnect) = &mut self.reconnect {
            reconnect.next_try = Instant::now() + away;
        }
    }
}
