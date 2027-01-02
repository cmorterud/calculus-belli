//! Lockstep bookkeeping, with no network in it: which turns have arrived, which tick may run
//! next and with what, when to report a checksum, and what the relay has said about the
//! match. `OnlineMatch` feeds it messages from the socket; the driver asks it for ticks.

#![allow(clippy::disallowed_types)]

use std::collections::BTreeMap;
use std::time::Duration;

use web_time::Instant;

use super::protocol::{ClientMessage, PlayerInfo, RatingChange, RawTurn, ServerMessage, SlowPlayer, WaitReason};
use super::talk::{Heard, Said};
use super::watch::{WatchStatus, Watching};
use crate::ai::{ai_commands, AiBrain, Difficulty};
use crate::ai_strategy::Strategy;
use crate::seats::AiSeat;
use crate::sim::commands::{PlayerCommand, SimCommand};
use crate::sim::components::PlayerId;
use crate::sim::world::SimWorld;

/// What the player is shown about the connection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnlineStatus {
    pub players: Vec<PlayerInfo>,
    /// When one of them last came, went, or had the AI take over or hand back.
    pub players_changed: Option<Instant>,
    /// While the players' worlds are found to differ.
    pub desync: Option<Desync>,
    /// Turns that have arrived and not yet run: more than a few means this machine is behind.
    pub backlog: u32,
    /// Why the match ended, or the connection did.
    pub ended: Option<String>,
    /// The last thing the relay complained about.
    pub error: Option<String>,
    /// While the relay has paused the match for players who dropped out: who, and until when
    /// it waits for each before carrying on without them, and why.
    pub paused_for: Vec<Awaited>,
    /// The players whose games cannot keep up, for whom the relay runs the clock slower.
    pub slowed_for: Vec<SlowPlayer>,
    /// How long the relay takes to answer.
    pub round_trip: Option<Duration>,
    /// While this machine has lost the relay and is trying to get back: since when.
    pub reconnecting: Option<Instant>,
    /// Once someone has asked for a rematch: its match id, and the players who want it.
    pub rematch: Option<(String, Vec<u8>)>,
    /// What the match did to its players' ratings, once it has counted for them.
    pub rated: Vec<RatingChange>,
    /// How many people are watching the match.
    pub watchers: u32,
    /// When there last came to be more of them.
    pub watchers_came: Option<Instant>,
    /// For someone who watches it themselves: how that goes.
    pub watch: Option<WatchStatus>,
}

/// A player the match is paused for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Awaited {
    pub slot: u8,
    pub name: String,
    /// When the match goes on without them.
    pub until: Instant,
    pub why: WaitReason,
}

/// The players' worlds differ.
#[derive(Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Desync {
    /// The first tick after which they were found to.
    pub tick: u32,
    /// Going back to where they were the same and playing on from there did not help: from here
    /// on the machines play different matches.
    pub lasting: bool,
}

/// What a turn does.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Turn {
    /// Whose units go to the AI (true), or back to their player, before the commands.
    handovers: Vec<(PlayerId, bool)>,
    commands: Vec<PlayerCommand>,
}

/// The match as it was at one tick, to go back to.
struct Kept {
    world: SimWorld,
    brains: Vec<AiBrain>,
    /// The relay has said that everyone's world was the same.
    checked: bool,
}

pub struct Lockstep {
    /// Turns that have arrived and not run, by tick. Turns with no commands are absent.
    turns: BTreeMap<u32, Turn>,
    /// Every turn before this one has arrived.
    known_until: u32,
    /// The turn log has been asked for, and has not come.
    log_asked: bool,
    /// The AIs that command for players who are gone, and those with a seat of their own, in player order. Every machine runs them
    /// all, on the same ticks, so they give the same orders everywhere.
    brains: Vec<AiBrain>,
    seed: u64,
    /// At most two: the last checked one, and one whose check is still to come.
    kept: Vec<Kept>,
    /// Mismatches so far, and whether there is one to go back for.
    round: u32,
    going_back: bool,
    hash_every: u32,
    outbox: Vec<ClientMessage>,
    /// Chat and pings that have come in, for `OnlineMatch` to hand on.
    pub heard: Vec<Heard>,
    pub status: OnlineStatus,
    /// The match is only watched from here: when its ticks run, and how the players' worlds were.
    /// A watcher never goes back, and reports nothing.
    pub watching: Option<Watching>,
}

/// A match no tick of which has run, as another thread goes on with it (`Lockstep::hand_over`).
#[cfg(any(test, target_arch = "wasm32"))]
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LockstepState {
    turns: BTreeMap<u32, Turn>,
    known_until: u32,
    round: u32,
    hash_every: u32,
    seed: u64,
    watching: Option<Watching>,
}

impl Lockstep {
    /// What another thread needs to run the match from its start, with `status` and `outbox`
    /// handed on beside it.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn hand_over(self) -> LockstepState {
        assert!(self.kept.is_empty(), "only a match that has not begun is handed over");
        LockstepState { turns: self.turns, known_until: self.known_until, round: self.round, hash_every: self.hash_every, seed: self.seed, watching: self.watching }
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn take_over(state: LockstepState, status: OnlineStatus) -> Self {
        let LockstepState { turns, known_until, round, hash_every, seed, watching } = state;
        Self { turns, known_until, round, status, watching, ..Self::new(hash_every, seed) }
    }

    /// `seed` is the match's, which the AIs draw from.
    pub fn new(hash_every: u32, seed: u64) -> Self {
        Self { turns: BTreeMap::new(), known_until: 0, log_asked: false, brains: Vec::new(), seed, kept: Vec::new(), round: 0, going_back: false, hash_every: hash_every.max(1), outbox: Vec::new(), heard: Vec::new(), status: OnlineStatus::default(), watching: None }
    }

    /// Takes in one message from the relay.
    pub fn receive(&mut self, message: ServerMessage) {
        match message {
            ServerMessage::Turn(turn) => self.arrived(&turn),
            ServerMessage::Catchup { turns, next_turn, round } => {
                self.log_asked = false;
                self.round = self.round.max(round);
                // Coming back mid-match, the log repeats turns this machine already has (and
                // may have run): only the ones it missed are new.
                let known = self.known_until;
                for turn in turns.iter().filter(|turn| turn.turn >= known) {
                    self.queue(turn);
                }
                self.known_until = self.known_until.max(next_turn);
            }
            ServerMessage::Players { players } | ServerMessage::Welcome { players, .. } | ServerMessage::Start { players, .. } => {
                if self.status.players != players {
                    self.status.players = players;
                    self.status.players_changed = Some(Instant::now());
                }
            }
            ServerMessage::Checked { tick } => {
                if let Some(at) = self.kept.iter().rposition(|kept| kept.world.current_tick <= tick) {
                    self.kept.drain(..at);
                    self.kept[0].checked = true;
                }
                if self.status.desync.is_some_and(|desync| !desync.lasting && desync.tick <= tick) {
                    self.status.desync = None;
                }
            }
            ServerMessage::Desync { tick, round, lasting, .. } => {
                let first = self.status.desync.map_or(tick, |desync| desync.tick.min(tick));
                self.status.desync = Some(Desync { tick: first, lasting });
                self.round = self.round.max(round);
                self.going_back = !lasting;
            }
            ServerMessage::Ended { reason } => self.status.ended = Some(reason),
            ServerMessage::Error { message } => self.status.error = Some(message),
            ServerMessage::Paused { waiting } => {
                let now = Instant::now();
                self.status.paused_for = waiting.into_iter().map(|player| Awaited { slot: player.slot, name: player.name, until: now + Duration::from_secs(player.seconds_left.into()), why: player.why }).collect();
            }
            ServerMessage::Pace { slowed_for } => self.status.slowed_for = slowed_for,
            ServerMessage::Resumed => self.status.paused_for.clear(),
            ServerMessage::Rematch { match_id, asked } => self.status.rematch = Some((match_id, asked)),
            ServerMessage::Rated { changes } => self.status.rated = changes,
            ServerMessage::Chat { slot, team, text } => self.heard.push(Heard { slot, team, said: Said::Text(text) }),
            ServerMessage::Mark { slot, team, kind, at } => self.heard.push(Heard { slot, team, said: Said::Mark { kind, at: at.map(f64::from) } }),
            ServerMessage::Watchers { count } => {
                if count > self.status.watchers {
                    self.status.watchers_came = Some(Instant::now());
                }
                self.status.watchers = count;
            }
            ServerMessage::Live(live) => {
                if let Some(watching) = &mut self.watching {
                    watching.stands(live);
                }
            }
            ServerMessage::Sums { sums } => {
                if let Some(watching) = &mut self.watching {
                    watching.told(sums);
                }
            }
            ServerMessage::Setup { .. } | ServerMessage::Seated { .. } => {}
            ServerMessage::Countdown { .. } => {}
            ServerMessage::Pong { .. } => {}
        }
    }

    fn arrived(&mut self, turn: &RawTurn) {
        // One further on than the next means that some went missing. Run without them, this world
        // would part from the others', so wait for them instead.
        if turn.turn > self.known_until {
            if !std::mem::replace(&mut self.log_asked, true) {
                self.outbox.push(ClientMessage::Log { from: self.known_until });
            }
            return;
        }
        if turn.turn == self.known_until {
            self.queue(turn);
            self.known_until += 1;
        }
    }

    fn queue(&mut self, turn: &RawTurn) {
        let given = Turn { handovers: turn.handovers(), commands: turn.read() };
        if given != Turn::default() {
            self.turns.insert(turn.turn, given);
        }
    }

    /// The first turn that has not arrived.
    pub const fn known_until(&self) -> u32 {
        self.known_until
    }

    /// Turns that have arrived and not yet run, with the world at `tick`.
    pub fn backlog(&self, tick: u32) -> u32 {
        self.known_until.saturating_sub(tick)
    }

    /// The commands for the world's next tick, each cut down to its sender's own units, or
    /// `None` if its turn has not arrived. `opening` is the scenario's, given on tick 0.
    pub fn next_tick(&mut self, world: &SimWorld, opening: &[SimCommand]) -> Option<Vec<SimCommand>> {
        let tick = world.current_tick;
        if tick >= self.known_until {
            return None;
        }
        if self.kept.is_empty() && self.watching.is_none() {
            // Where every match starts is the same for everyone.
            self.keep(world, tick == 0);
        }
        let mut commands = if tick == 0 { opening.to_vec() } else { Vec::new() };
        if tick == 0 {
            self.brains = self.computers(world);
        }
        let given = self.turns.remove(&tick).unwrap_or_default();
        for (player, to_ai) in given.handovers {
            self.brains.retain(|brain| brain.player() != player);
            if to_ai && player.index() < world.players.len() {
                self.brains.push(AiBrain::for_player(world, player, self.seed, Difficulty::Normal, Strategy::balanced()));
                self.brains.sort_by_key(AiBrain::player);
            }
        }
        commands.extend(world.owned_commands(&given.commands));
        commands.extend(world.owned_commands(&ai_commands(world, &mut self.brains)));
        Some(commands)
    }

    /// The AIs that have seats of their own, as the match starts.
    fn computers(&self, world: &SimWorld) -> Vec<AiBrain> {
        let mut seats: Vec<_> = self.status.players.iter().filter_map(|player| Some((player.slot, player.computer.as_ref()?))).filter(|&(slot, _)| usize::from(slot) < world.players.len()).collect();
        seats.sort_by_key(|&(slot, _)| slot);
        seats
            .into_iter()
            .map(|(slot, computer)| {
                let ai = AiSeat::named(&computer.level, &computer.strategy, self.seed, slot.into()).unwrap_or(AiSeat { difficulty: Difficulty::Normal, strategy: Strategy::balanced() });
                let brain = AiBrain::for_player(world, PlayerId(slot), self.seed, ai.difficulty, ai.strategy);
                let team = world.players[usize::from(slot)];
                let beside = self.status.players.iter().any(|player| player.computer.is_none() && world.players.get(usize::from(player.slot)) == Some(&team));
                if beside { brain.beside_a_person(ai.difficulty) } else { brain }
            })
            .collect()
    }

    /// After a tick has run: reports the world's checksum when one is due.
    pub fn ran(&mut self, world: &SimWorld) {
        let tick = world.current_tick;
        if let Some(watching) = &mut self.watching {
            if !watching.is_same(world) && self.status.desync.is_none() {
                self.status.desync = Some(Desync { tick, lasting: true });
            }
        } else if tick > 0 && tick.is_multiple_of(self.hash_every) {
            self.outbox.push(ClientMessage::Hash { tick, checksum: world.compute_checksum().to_string(), round: self.round });
            if self.kept.last().is_none_or(|kept| kept.checked && kept.world.current_tick < tick) {
                self.keep(world, false);
            }
        }
        self.status.backlog = self.backlog(tick);
    }

    fn keep(&mut self, world: &SimWorld, checked: bool) {
        self.kept.push(Kept { world: world.clone(), brains: self.brains.clone(), checked });
    }

    /// After a mismatch, the last world that was the same for everyone, to play on from in place
    /// of this one; the turns since come again from the relay's log.
    pub fn go_back(&mut self) -> Option<SimWorld> {
        if !std::mem::take(&mut self.going_back) {
            return None;
        }
        self.kept.retain(|kept| kept.checked);
        let kept = self.kept.last()?;
        self.brains.clone_from(&kept.brains);
        self.turns.clear();
        self.known_until = kept.world.current_tick;
        self.log_asked = true;
        self.outbox.push(ClientMessage::Log { from: self.known_until });
        Some(kept.world.clone())
    }

    pub fn send(&mut self, message: ClientMessage) {
        self.outbox.push(message);
    }

    /// What is waiting to go to the relay.
    pub fn take_outbox(&mut self) -> Vec<ClientMessage> {
        std::mem::take(&mut self.outbox)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::protocol::RawTurn;
    use crate::sim::components::{PlayerId, SimId};

    fn turn(turn: u32, commands: &[PlayerCommand]) -> ServerMessage {
        ServerMessage::Turn(RawTurn { turn, commands: commands.iter().map(|command| serde_json::to_value(command).unwrap()).collect() })
    }

    #[test]
    fn a_tick_waits_for_its_turn_and_runs_its_commands_in_order() {
        let mut world = crate::sim::scenario::skirmish(1).world;
        let blue = world.players_of(crate::sim::components::Team::Blue).next().unwrap();
        let red = world.players_of(crate::sim::components::Team::Red).next().unwrap();
        let own = |player: PlayerId| world.units.iter().map(|&(id, _)| id).find(|&id| world.owns(player, id)).unwrap();
        let (blue_unit, red_unit) = (own(blue), own(red));
        let mut lockstep = Lockstep::new(100, 1);
        assert_eq!(lockstep.next_tick(&world, &[]), None, "no turn yet, no tick");

        lockstep.receive(turn(0, &[]));
        assert_eq!(lockstep.next_tick(&world, &[]), Some(vec![]));
        world.advance_tick(&[]);
        assert_eq!(lockstep.next_tick(&world, &[]), None);

        // Red tries to stop Blue's unit along with its own: only its own is kept.
        let stop = |units| SimCommand::Stop { units };
        lockstep.receive(turn(1, &[PlayerCommand { player: blue, command: stop(vec![blue_unit]) }, PlayerCommand { player: red, command: stop(vec![blue_unit, red_unit]) }, PlayerCommand { player: red, command: stop(vec![blue_unit]) }]));
        assert_eq!(lockstep.next_tick(&world, &[]), Some(vec![stop(vec![blue_unit]), stop(vec![red_unit])]));
    }

    #[test]
    fn catching_up_knows_the_empty_turns_too() {
        let world = crate::sim::scenario::skirmish(1).world;
        let mut lockstep = Lockstep::new(100, 1);
        let command = PlayerCommand { player: PlayerId(0), command: SimCommand::Stop { units: vec![SimId(999_999)] } };
        let ServerMessage::Turn(raw) = turn(40, &[command]) else { unreachable!() };
        lockstep.receive(ServerMessage::Catchup { turns: vec![raw], next_turn: 120, round: 0 });
        assert_eq!(lockstep.backlog(0), 120);
        assert_eq!(lockstep.next_tick(&world, &[]), Some(vec![]));
    }

    #[test]
    fn coming_back_takes_only_the_turns_it_missed() {
        let mut world = crate::sim::scenario::skirmish(1).world;
        let mut lockstep = Lockstep::new(100, 1);
        let stop = |turn_at| {
            let ServerMessage::Turn(raw) = turn(turn_at, &[PlayerCommand { player: PlayerId(0), command: SimCommand::Stop { units: vec![SimId(999_999)] } }]) else { unreachable!() };
            raw
        };
        lockstep.receive(ServerMessage::Turn(stop(0)));
        lockstep.receive(turn(1, &[]));
        for _ in 0..2 {
            let commands = lockstep.next_tick(&world, &[]).unwrap();
            world.advance_tick(&commands);
        }
        // Back after a drop: the log has turn 0 again, which already ran, and turn 5, missed.
        lockstep.receive(ServerMessage::Catchup { turns: vec![stop(0), stop(5)], next_turn: 8, round: 0 });
        assert_eq!(lockstep.turns.keys().copied().collect::<Vec<_>>(), vec![5], "turn 0 is not queued again");
        assert_eq!(lockstep.backlog(world.current_tick), 6);
    }

    #[test]
    fn the_relay_pausing_and_resuming_shows_in_the_status() {
        let mut lockstep = Lockstep::new(100, 1);
        lockstep.receive(serde_json::from_str(r#"{"t":"paused","waiting":[{"slot":1,"name":"Ben","seconds_left":42}]}"#).unwrap());
        let awaited = &lockstep.status.paused_for[0];
        assert_eq!((awaited.name.as_str(), awaited.why), ("Ben", WaitReason::Away));
        assert!(awaited.until.saturating_duration_since(Instant::now()) > Duration::from_secs(40));
        lockstep.receive(serde_json::from_str(r#"{"t":"resumed"}"#).unwrap());
        assert!(lockstep.status.paused_for.is_empty());
    }

    #[test]
    fn checksums_go_out_every_hundred_ticks() {
        let mut world = crate::sim::scenario::skirmish(1).world;
        let mut lockstep = Lockstep::new(100, 1);
        for _ in 0..200 {
            world.advance_tick(&[]);
            lockstep.ran(&world);
        }
        let hashes: Vec<u32> = lockstep.take_outbox().into_iter().filter_map(|message| if let ClientMessage::Hash { tick, .. } = message { Some(tick) } else { None }).collect();
        assert_eq!(hashes, vec![100, 200]);
    }

    #[test]
    fn a_missing_turn_is_asked_for_and_waited_for() {
        let world = crate::sim::scenario::skirmish(1).world;
        let mut lockstep = Lockstep::new(100, 1);
        lockstep.receive(turn(0, &[]));
        lockstep.receive(turn(2, &[]));
        lockstep.receive(turn(3, &[]));
        assert_eq!(lockstep.backlog(world.current_tick), 1, "turn 1 is missing");
        assert!(matches!(lockstep.take_outbox()[..], [ClientMessage::Log { from: 1 }]), "asked for once");
        lockstep.receive(ServerMessage::Catchup { turns: vec![], next_turn: 5, round: 0 });
        lockstep.receive(turn(5, &[]));
        assert_eq!(lockstep.backlog(world.current_tick), 6);
    }

    /// Two machines with the same turns, one of which goes back and plays some again, with an AI
    /// that takes over partway: the same world in the end.
    #[test]
    fn going_back_plays_the_same_match_again_with_its_ai() {
        let handover = |at, control: &str| serde_json::from_str::<RawTurn>(&format!(r#"{{"turn":{at},"commands":[{{"player":1,"control":"{control}"}}]}}"#)).unwrap();
        let log = || vec![handover(50, "ai"), handover(330, "player")];
        let run = |lockstep: &mut Lockstep, world: &mut SimWorld, until: u32| {
            while world.current_tick < until {
                let commands = lockstep.next_tick(world, &[]).unwrap();
                world.advance_tick(&commands);
                lockstep.ran(world);
            }
        };
        let start = || {
            let mut lockstep = Lockstep::new(100, 1);
            lockstep.receive(ServerMessage::Catchup { turns: log(), next_turn: 400, round: 0 });
            (lockstep, crate::sim::scenario::skirmish(1).world)
        };
        let (mut steady, mut one) = start();
        run(&mut steady, &mut one, 400);

        let (mut lockstep, mut two) = start();
        run(&mut lockstep, &mut two, 200);
        lockstep.receive(ServerMessage::Checked { tick: 100 });
        // Something goes wrong on this machine alone.
        two.advance_tick(&[]);
        let units = two.units.iter().map(|&(id, _)| id).collect();
        two.advance_tick(&[SimCommand::SelfDestruct { units }]);
        lockstep.receive(serde_json::from_str(r#"{"t":"desync","tick":200,"checksums":[],"round":1,"lasting":false}"#).unwrap());
        lockstep.take_outbox();
        two = lockstep.go_back().expect("somewhere to go back to");
        assert_eq!(two.current_tick, 100);
        assert!(matches!(lockstep.take_outbox()[..], [ClientMessage::Log { from: 100 }]));
        assert_eq!(lockstep.next_tick(&two, &[]), None, "not before the log is there");
        lockstep.receive(ServerMessage::Catchup { turns: vec![handover(330, "player")], next_turn: 400, round: 1 });
        run(&mut lockstep, &mut two, 400);
        assert_eq!(two.compute_checksum(), one.compute_checksum());
        assert!(two.units.len() > crate::sim::scenario::skirmish(1).world.units.len(), "the AI built something");
        assert!(lockstep.take_outbox().iter().all(|message| matches!(message, ClientMessage::Hash { round: 1, .. })));
        lockstep.receive(ServerMessage::Checked { tick: 200 });
        assert_eq!(lockstep.status.desync, None);
    }
}
