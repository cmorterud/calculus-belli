//! The messages between the game and the online relay (server/), as JSON text over one
//! WebSocket a player. server/src/protocol.ts is the other half: keep the two in step, and
//! bump `PROTOCOL` on both sides when a change would break a match between an old build and a new
//! one. Both sides skip messages they do not know, so one that can be missed, such as chat, needs
//! no bump.

use serde::{Deserialize, Serialize};

use crate::replay::MapRef;
use crate::sim::commands::{PlayerCommand, SimCommand};
use crate::sim::components::{PlayerId, Team};
use crate::sim::world::MatchResult;

pub const PROTOCOL: u32 = 3;

/// What a match is played on, chosen by whoever hosts it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchSettings {
    /// At most 2^53, so that the relay, which reads it as a JavaScript number, keeps it exact.
    pub seed: u64,
    pub map: MapRef,
    pub per_team: usize,
    /// The number of each seat's start, where the host chose them (`MapSource::at_starts`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub starts: Vec<u8>,
    pub fog: bool,
    /// The players met through Quick Match: what they type to each other shows only for those who
    /// turned that on (`Settings::chat_with_strangers`). Set by the relay, never by a host.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strangers: bool,
    /// Set up in the lobby, where the host may change any of this until the match starts, and
    /// give seats to AIs (`Computer`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lobby: bool,
    /// The build every player must run (`build_version`): another build would play another match.
    pub version: String,
}

impl MatchSettings {
    /// How many seats the match has.
    pub fn seats(&self) -> usize {
        self.per_team.max(1) * 2
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerInfo {
    pub slot: u8,
    pub name: String,
    /// The faction they play, by its id in data/factions.toml: settled once the match starts.
    #[serde(default)]
    pub faction: String,
    pub connected: bool,
    /// Ready to start: the match starts once every seat is taken and every player is ready.
    #[serde(default)]
    pub ready: bool,
    /// The AI commands their units: they left, or were away for longer than the match waits.
    #[serde(default)]
    pub ai: bool,
    /// They left the match, rather than dropping out of it.
    #[serde(default)]
    pub left: bool,
    /// The seat is an AI's from the start, and nobody's: which one.
    #[serde(default)]
    pub computer: Option<Computer>,
    /// They set up the match, and may change it until it starts.
    #[serde(default)]
    pub host: bool,
}

/// The AI in a seat of an online match, which every player's game runs for itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Computer {
    /// `Difficulty::from_name`'s.
    pub level: String,
    /// By its id in data/ai_strategies.toml, or "random".
    pub strategy: String,
}

/// Why the match waits for a player.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WaitReason {
    /// They dropped out.
    #[default]
    Away,
    /// Their game is behind the others': still loading, or catching up.
    Behind,
}

/// A player the match is paused for, and how long it will still wait for them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwaitedPlayer {
    pub slot: u8,
    pub name: String,
    pub seconds_left: u32,
    #[serde(default)]
    pub why: WaitReason,
}

/// A player whose game cannot keep up, for whom the clock runs slower.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlowPlayer {
    pub slot: u8,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotChecksum {
    pub slot: u8,
    pub checksum: String,
}

/// What a ping on the map says.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarkKind {
    Look,
    Attack,
    Help,
}

/// The longest chat line, in characters.
pub const MAX_CHAT_CHARS: usize = 200;

/// A turn as the relay sends it: the commands each stay raw JSON until they are read, so that
/// one a client cannot read (a newer build's, a broken one) is dropped on its own, the same way
/// on every machine, rather than losing the whole turn.
#[derive(Clone, Debug, Deserialize)]
pub struct RawTurn {
    pub turn: u32,
    pub commands: Vec<serde_json::Value>,
}

impl RawTurn {
    pub fn read(&self) -> Vec<PlayerCommand> {
        self.commands.iter().filter_map(|value| PlayerCommand::deserialize(value).ok()).collect()
    }

    /// Whose units change hands with this turn: to the AI (true), or back to their player.
    pub fn handovers(&self) -> Vec<(PlayerId, bool)> {
        #[derive(Deserialize)]
        struct Handover {
            player: PlayerId,
            control: Control,
        }
        #[derive(Deserialize, PartialEq)]
        #[serde(rename_all = "lowercase")]
        enum Control {
            Ai,
            Player,
        }
        self.commands.iter().filter_map(|value| Handover::deserialize(value).ok()).map(|given| (given.player, given.control == Control::Ai)).collect()
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum ClientMessage {
    Hello {
        protocol: u32,
        version: String,
        name: String,
        /// The faction to play, by its id, for a new seat; one taken again keeps its own.
        #[serde(skip_serializing_if = "Option::is_none")]
        faction: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        token: Option<String>,
        /// The first turn this game lacks: 0 when it starts afresh.
        from: u32,
        /// This game runs the AIs in a match's seats. The relay turns one that does not away from
        /// a match that may have some.
        lobby: bool,
    },
    Orders {
        commands: Vec<SimCommand>,
        /// How many orders this game sent before these, so that the relay knows any sent twice.
        seq: u32,
    },
    /// The world's checksum after `tick`, as text, since JavaScript numbers cannot hold a u64.
    Hash {
        tick: u32,
        checksum: String,
        /// How many mismatches this game has gone back for (`ServerMessage::Desync`).
        round: u32,
    },
    /// Asks for the turn log from this turn on.
    Log {
        from: u32,
    },
    /// Ready to start, or not after all.
    Ready {
        ready: bool,
    },
    /// Picks another faction, before the match starts, which makes this player not ready.
    Faction {
        faction: String,
    },
    /// Asks for a rematch: the same players and map, sides swapped, a new seed.
    Rematch,
    /// A line of chat, to the sender's team or to everyone.
    Chat {
        team: bool,
        text: String,
    },
    /// A ping on the map, in whole world units, to the sender's team or to everyone.
    Mark {
        team: bool,
        kind: MarkKind,
        at: [i32; 2],
    },
    Leave,
    /// Every second: that this game is there, how far it has played, and whether its player's
    /// part in the match is over.
    Ping {
        id: u32,
        #[serde(skip_serializing_if = "Option::is_none")]
        tick: Option<u32>,
        out: bool,
        /// How the match came out, once it has.
        #[serde(skip_serializing_if = "Option::is_none")]
        result: Option<SaidResult>,
    },
}

/// How a match came out, as the relay is told: the relay plays nothing itself, and goes by what the
/// games agree on (server/src/results.ts).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SaidResult {
    Blue,
    Red,
    Draw,
}

impl From<MatchResult> for SaidResult {
    fn from(result: MatchResult) -> Self {
        match result {
            MatchResult::Winner(Team::Blue) => Self::Blue,
            MatchResult::Winner(Team::Red) => Self::Red,
            MatchResult::Draw => Self::Draw,
        }
    }
}

/// What a match did to the rating of the player in `slot`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RatingChange {
    pub slot: u8,
    pub before: i32,
    pub after: i32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum ServerMessage {
    Welcome { match_id: String, slot: u8, token: String, settings: MatchSettings, players: Vec<PlayerInfo> },
    Players { players: Vec<PlayerInfo> },
    Start { settings: MatchSettings, players: Vec<PlayerInfo>, turn_ms: u32, hash_every: u32 },
    /// The host changed what the match is played on, before it starts.
    Setup { settings: MatchSettings },
    /// This player has another seat now: they moved, or the host changed how many there are.
    Seated { slot: u8 },
    Turn(RawTurn),
    /// Every turn so far that had commands, for a player who joins late or comes back; every
    /// turn before `next_turn` that is not here had none.
    Catchup {
        turns: Vec<RawTurn>,
        next_turn: u32,
        /// How many mismatches there have been so far.
        #[serde(default)]
        round: u32,
    },
    /// Every player's world was the same after this tick.
    Checked { tick: u32 },
    /// The worlds differ after this tick. Everyone goes back to the last checked tick and plays on
    /// from there by the relay's log; `lasting` says that this did not help.
    Desync {
        tick: u32,
        checksums: Vec<SlotChecksum>,
        #[serde(default)]
        round: u32,
        #[serde(default = "yes")]
        lasting: bool,
    },
    Ended { reason: String },
    Error { message: String },
    Pong { id: u32 },
    /// The relay holds the turn clock until these players come back or their wait runs out.
    Paused { waiting: Vec<AwaitedPlayer> },
    /// The turn clock runs again.
    Resumed,
    /// The clock runs slower than normal for these players; none, at normal speed.
    Pace { slowed_for: Vec<SlowPlayer> },
    /// The match starts in this many seconds, or (`None`) the countdown stopped.
    Countdown { seconds: Option<u32> },
    /// A rematch exists, with this match's seats and tokens; `asked` are the players who want it.
    Rematch { match_id: String, asked: Vec<u8> },
    /// The result counted for the players' ratings, as they have accounts on the website.
    Rated { changes: Vec<RatingChange> },
    /// Chat and pings from the player in `slot`; the sender is sent their own.
    Chat { slot: u8, team: bool, text: String },
    Mark { slot: u8, team: bool, kind: MarkKind, at: [i32; 2] },
    /// How many people are watching the match.
    Watchers { count: u32 },
    /// To someone watching: how the match itself stands (`net::watch`).
    Live(super::watch::Live),
    /// To someone watching: the players' checksums after ticks to come.
    Sums { sums: Vec<(u32, String)> },
}

/// A relay from before `lasting` does nothing about a mismatch.
const fn yes() -> bool {
    true
}

/// This build, as far as playing the same match goes: the game's version, which names the
/// simulation's build, and the unit data, which a mod could change.
pub fn build_version(units_hash: u64) -> String {
    format!("{}-{units_hash:016x}", sim_core::VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::fp::{Fp, Vec2Fp};
    use crate::sim::components::SimId;

    #[test]
    fn messages_read_as_the_relay_writes_them() {
        let turn: ServerMessage = serde_json::from_str(r#"{"t":"turn","turn":7,"commands":[{"player":1,"command":{"Stop":{"units":[4]}}},{"player":0,"command":{"Nonsense":{}}}]}"#).unwrap();
        let ServerMessage::Turn(turn) = turn else { panic!("a turn") };
        assert_eq!(turn.turn, 7);
        // The command this build cannot read is dropped; the other stays.
        assert_eq!(turn.read(), vec![PlayerCommand { player: PlayerId(1), command: SimCommand::Stop { units: vec![SimId(4)] } }]);

        let handed: ServerMessage = serde_json::from_str(r#"{"t":"turn","turn":8,"commands":[{"player":1,"control":"ai"},{"player":0,"control":"player"},{"player":0,"command":{"Stop":{"units":[4]}}}]}"#).unwrap();
        let ServerMessage::Turn(handed) = handed else { panic!("a turn") };
        assert_eq!((handed.handovers(), handed.read().len()), (vec![(PlayerId(1), true), (PlayerId(0), false)], 1));

        let start: ServerMessage = serde_json::from_str(r#"{"t":"start","settings":{"seed":9,"map":"Skirmish","per_team":1,"fog":true,"version":"v"},"players":[{"slot":0,"name":"Ann","faction":"breakers","connected":true}],"turn_ms":100,"hash_every":100}"#).unwrap();
        assert!(matches!(start, ServerMessage::Start { settings: MatchSettings { seed: 9, map: MapRef::Skirmish, .. }, .. }));
    }

    #[test]
    fn orders_go_out_tagged_and_exact() {
        let goal = Vec2Fp::new(Fp::from_bits(123_457), Fp::from_bits(-5));
        let text = serde_json::to_string(&ClientMessage::Orders { commands: vec![SimCommand::Move { units: vec![SimId(3)], goal }], seq: 4 }).unwrap();
        assert_eq!(text, r#"{"t":"orders","commands":[{"Move":{"units":[3],"goal":[123457,-5]}}],"seq":4}"#);
        let hello = serde_json::to_string(&ClientMessage::Hello { protocol: 1, version: "v".into(), name: "Ann".into(), faction: Some("breakers".into()), token: None, from: 0, lobby: true }).unwrap();
        assert_eq!(hello, r#"{"t":"hello","protocol":1,"version":"v","name":"Ann","faction":"breakers","from":0,"lobby":true}"#);
        let mark = serde_json::to_string(&ClientMessage::Mark { team: true, kind: MarkKind::Help, at: [40, -7] }).unwrap();
        assert_eq!(mark, r#"{"t":"mark","team":true,"kind":"help","at":[40,-7]}"#);
        let ping = |result: Option<MatchResult>| serde_json::to_string(&ClientMessage::Ping { id: 2, tick: Some(9), out: false, result: result.map(SaidResult::from) }).unwrap();
        assert_eq!(ping(None), r#"{"t":"ping","id":2,"tick":9,"out":false}"#);
        assert_eq!(ping(Some(MatchResult::Winner(Team::Red))), r#"{"t":"ping","id":2,"tick":9,"out":false,"result":"red"}"#);
        assert_eq!(ping(Some(MatchResult::Draw)), r#"{"t":"ping","id":2,"tick":9,"out":false,"result":"draw"}"#);
    }
}
