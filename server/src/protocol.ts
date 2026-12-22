// The messages between the game and the relay, as JSON text over one WebSocket per player.
// The Rust side is src/net/protocol.rs; keep the two in step, and bump PROTOCOL
// when a change would break a match between an old build and a new one. A message that either side
// can ignore without harm, such as chat, needs no bump: a bump turns away players mid-match whose
// page loaded before the relay was updated.
//
// Orders are opaque here: the relay never reads a command, it only stamps it with the slot of the
// player who sent it and the turn it lands in. Every client applies a turn's commands in the
// order given, which is slot order and then the order each player sent them.

export const PROTOCOL = 3;

/** How long a turn lasts: one simulation tick. */
export const TURN_MS = 100;

/** A player who drops for less than this does not pause the match: a blip, not a departure. */
export const PAUSE_GRACE_MS = 2000;

/** How long a match waits, paused, for a dropped player before it carries on without them. */
export const RECONNECT_WAIT_MS = 60_000;

/** Once every seat is taken and everyone is ready, the match starts after this long. */
export const COUNTDOWN_MS = 3000;

/** A player who drops out of a match that has not started loses their seat after this long. */
export const WAITING_SEAT_MS = 30_000;

/** How often clients report a world checksum, in ticks, matching the replay file's cadence. */
export const HASH_EVERY = 100;

/** What a match is played on, chosen by whoever creates it. `map` is the replay format's MapRef. */
export interface MatchSettings {
  seed: number;
  map: unknown;
  per_team: number;
  fog: boolean;
  /** The build both players must run: the units data hash and the engine's version. */
  version: string;
}

export interface PlayerInfo {
  slot: number;
  name: string;
  connected: boolean;
  /** Ready to start: the match starts once every seat is taken and every player is ready. */
  ready: boolean;
}

/** A command from one player, as the replay file stores it. */
export interface PlayerCommand {
  player: number;
  command: unknown;
}

/** What a ping on the map says. */
export const MARK_KINDS = ["look", "attack", "help"] as const;
export type MarkKind = (typeof MARK_KINDS)[number];

/** The longest chat line, in characters. */
export const MAX_CHAT_CHARS = 200;
/** The most chat lines and pings together that one player may send in TALK_WINDOW_MS. */
export const MAX_TALK = 8;
export const TALK_WINDOW_MS = 10_000;

export type ClientMessage =
  | { t: "hello"; protocol: number; version: string; name: string; token?: string }
  | { t: "orders"; commands: unknown[] }
  | { t: "hash"; tick: number; checksum: string }
  | { t: "ready"; ready: boolean }
  /** Asks for a rematch: the same players and map, sides swapped, a new seed. */
  | { t: "rematch" }
  /** A line of chat, to the sender's team or to everyone. */
  | { t: "chat"; team: boolean; text: string }
  /** A ping on the map, in whole world units, to the sender's team or to everyone. */
  | { t: "mark"; team: boolean; kind: MarkKind; at: [number, number] }
  | { t: "leave" }
  | { t: "ping"; id: number };

export type ServerMessage =
  | { t: "welcome"; match_id: string; slot: number; token: string; settings: MatchSettings; players: PlayerInfo[] }
  | { t: "players"; players: PlayerInfo[] }
  | { t: "start"; settings: MatchSettings; players: PlayerInfo[]; turn_ms: number; hash_every: number }
  | { t: "turn"; turn: number; commands: PlayerCommand[] }
  | { t: "catchup"; turns: { turn: number; commands: PlayerCommand[] }[]; next_turn: number }
  | { t: "desync"; tick: number; checksums: { slot: number; checksum: string }[] }
  | { t: "ended"; reason: string }
  | { t: "error"; message: string }
  | { t: "pong"; id: number }
  /** The match is paused until these players come back, or until each one's wait runs out. */
  | { t: "paused"; waiting: { slot: number; name: string; seconds_left: number }[] }
  /** The match goes on: everyone is back, or the wait for those still away ran out. */
  | { t: "resumed" }
  /** The match starts in this many seconds, or (null) the countdown stopped. */
  | { t: "countdown"; seconds: number | null }
  /** A rematch exists, with the same seats (and tokens) as this match; `asked` are the players who asked. */
  | { t: "rematch"; match_id: string; asked: number[] }
  /** Chat and pings, sent to the sender too, so that everyone sees them in the same order. */
  | { t: "chat"; slot: number; team: boolean; text: string }
  | { t: "mark"; slot: number; team: boolean; kind: MarkKind; at: [number, number] };

/** The most commands one player may send in a turn, and the largest message accepted. */
export const MAX_COMMANDS_PER_TURN = 256;
export const MAX_MESSAGE_BYTES = 64 * 1024;
