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

/** How many players a side a match may have. */
export const TEAM_SIZES = [1, 2, 3, 4, 6];
/** The most players in a match: a 6v6. */
export const MOST_PLAYERS = 12;

/** How long a turn lasts: one simulation tick. */
export const TURN_MS = 100;

/** A player who drops for less than this does not pause the match: a blip, not a departure. */
export const PAUSE_GRACE_MS = 2000;

/** How long a match waits, paused, for a dropped player before it carries on without them. */
export const RECONNECT_WAIT_MS = 60_000;

/** The longest one player can keep a match waiting in all, however often they drop out. */
export const MAX_WAIT_MS = 180_000;

/**
 * A player whose game has been silent this long has dropped out, though their connection never
 * closed: a phone that lost its signal, or a laptop that went to sleep, says no goodbye. Games
 * ping every second.
 */
export const SILENT_MS = 5000;

/** A connection silent this long is closed, so that a match nobody plays can end. */
export const DEAD_MS = 90_000;

/** A player this many turns behind has caught up: a ping's age and the way here count as turns. */
export const CAUGHT_UP = 20;
/** Past this many turns behind, a player's game cannot keep up, and the clock runs slower for it... */
export const SLOW_BEHIND = 30;
/** ...down to this share of its normal speed... */
export const SLOWEST = 0.5;
/** ...and past this many it stops until they have caught up. */
export const HOLD_BEHIND = 100;

/** Once every seat is taken and everyone is ready, the match starts after this long. */
export const COUNTDOWN_MS = 3000;

/** A player who drops out of a match that has not started loses their seat after this long. */
export const WAITING_SEAT_MS = 30_000;

/** How often clients report a world checksum, in ticks, matching the replay file's cadence. */
export const HASH_EVERY = 100;

/**
 * How many turns behind the players whoever watches a match is kept: 3 minutes of play. Turns rather
 * than minutes, so that a match that waits for somebody does not give its latest away. The game's
 * texts and the privacy page say "about 3 minutes".
 */
export const WATCH_BEHIND = 1800;
/** Watchers are sent the turns this many at a time. */
export const WATCH_EVERY = 10;
/** The seat a watcher is told they have, which is nobody's (src/net/watch.rs has the same). */
export const WATCHER_SLOT = 255;
/** A watcher's ping, always the same, which Cloudflare answers itself (src/watch.ts). */
export const WATCH_PING = '{"t":"ping","id":4294967295}';
export const WATCH_PONG = '{"t":"pong","id":4294967295}';

/** The factions' ids, by their number in a replay (data/factions.toml; a test in src/site.rs). */
export const FACTION_IDS = ["garrison", "breakers", "directorate"];

/** The most a match's settings may take as JSON: a map file is about 3 KB. */
export const MOST_SETTINGS = 16 * 1024;

/** A faction a player asks for, if there is one of that name. Without one they play the first. */
export function factionOf(asked: unknown): string | undefined {
  return FACTION_IDS.find((id) => id === asked);
}

/** What a match is played on, chosen by whoever creates it. `map` is the replay format's MapRef. */
export interface MatchSettings {
  seed: number;
  map: unknown;
  per_team: number;
  /** The number of each seat's start on the map, where the host chose them (`startsOf`). */
  starts?: number[];
  fog: boolean;
  /**
   * The players met through Quick Match, so what they type to each other shows only for those who
   * turned that on, and their names are the server's (src/names.ts). In a rematch too.
   */
  strangers?: boolean;
  /**
   * Set up in the lobby: until it starts the host may change it and give seats to AIs (`setup`),
   * and anyone may take another seat (`move`). In a rematch too.
   */
  lobby?: boolean;
  /** The build both players must run: the units data hash and the engine's version. */
  version: string;
}

/** The AI in a seat. Every game runs it for itself, so nothing of it crosses the network. */
export interface Computer {
  level: string;
  /** By its id in data/ai_strategies.toml, or "random". */
  strategy: string;
}

/** The AI's levels and strategies, by their ids (a test in src/site.rs holds them to the game's). */
export const AI_LEVELS = ["beginner", "easy", "normal", "hard", "expert"];
export const AI_STRATEGIES = ["balanced", "rush", "tech", "air", "naval", "turtle", "random"];

export function computerOf(asked: unknown): Computer | undefined {
  const { level, strategy } = (asked ?? {}) as Partial<Computer>;
  return AI_LEVELS.includes(level!) && AI_STRATEGIES.includes(strategy!) ? { level: level!, strategy: strategy! } : undefined;
}

/**
 * The starts asked for, if they can be: a number for each seat, and no start twice. Which numbers the
 * map has is for the games to know: they do not start on one it lacks.
 */
export function startsOf(asked: unknown, seats: number): number[] | undefined {
  const fits = Array.isArray(asked) && asked.length === seats && new Set(asked).size === seats && asked.every((n) => Number.isInteger(n) && n >= 1 && n <= 99);
  return fits ? (asked as number[]) : undefined;
}

/** What the host changes of a match in the lobby. What is left out stays. */
export interface Setup {
  map?: unknown;
  per_team?: number;
  /** Null for the map's own, which another map or number of seats also goes back to. */
  starts?: number[] | null;
  fog?: boolean;
  seed?: number;
  /**
   * Seats to change: an AI for this one, whoever sat there, or (null) nobody, so that a player can
   * take it. A faction is an AI's; players pick their own.
   */
  seats?: { slot: number; computer?: Computer | null; faction?: string }[];
}

export interface PlayerInfo {
  slot: number;
  name: string;
  /** The faction they play, by its id: their pick, which is settled once the match starts. */
  faction: string;
  connected: boolean;
  /** Ready to start: the match starts once every seat is taken and every player is ready. */
  ready: boolean;
  /** The AI commands their units: they left, or were away for longer than the match waits. */
  ai: boolean;
  /** They left the match, rather than dropping out of it. */
  left: boolean;
  /** The seat is this AI's from the start, and no player's. */
  computer?: Computer;
  /** They set up the match in the lobby, and may change it until it starts. */
  host?: boolean;
}

/** A command from one player, as the replay file stores it. */
export interface PlayerCommand {
  player: number;
  command: unknown;
}

/**
 * Who commands a player's units from this turn on: the AI, which every game runs for itself, or
 * the player again. It stands in a turn, ahead of the commands, so every game switches on the
 * same tick, and one that plays the log again does too.
 */
export interface Handover {
  player: number;
  control: "ai" | "player";
}

export type TurnEntry = PlayerCommand | Handover;

/** Why the match waits for a player: they dropped out, or their game is behind the others'. */
export type WaitReason = "away" | "behind";

/** What a ping on the map says. */
export const MARK_KINDS = ["look", "attack", "help"] as const;
export type MarkKind = (typeof MARK_KINDS)[number];

/** The longest chat line, in characters. */
export const MAX_CHAT_CHARS = 200;
/** The most chat lines and pings together that one player may send in TALK_WINDOW_MS. */
export const MAX_TALK = 8;
export const TALK_WINDOW_MS = 10_000;

export type ClientMessage =
  | { t: "hello"; protocol: number; version: string; name: string; /** The faction to play, for a new seat; one taken again keeps its own. */ faction?: string; token?: string; /** The first turn this game lacks: 0 for one starting afresh. */ from?: number; /** It plays the AIs in a match's seats, as a match from the lobby needs. */ lobby?: boolean }
  /** `seq` counts the orders this game sent before these, so that any sent twice, around a drop, count once. */
  | { t: "orders"; commands: unknown[]; seq?: number }
  /** `round` is how many mismatches the game has gone back for (`desync`). */
  | { t: "hash"; tick: number; checksum: string; round?: number }
  /** Asks for the turn log from this turn on (`catchup`). */
  | { t: "log"; from: number }
  | { t: "ready"; ready: boolean }
  /** Picks another faction, before the match starts. The player is then not ready until they say so again. */
  | { t: "faction"; faction: string }
  /** In the lobby, from the host: changes the match. Nobody is ready after it. */
  | ({ t: "setup" } & Setup)
  /** In the lobby: takes a free seat, or an AI's, which then gets this player's. Nobody is ready after it. */
  | { t: "move"; slot: number }
  /** Asks for a rematch: the same players and map, sides swapped, a new seed. */
  | { t: "rematch" }
  /** A line of chat, to the sender's team or to everyone. */
  | { t: "chat"; team: boolean; text: string }
  /** A ping on the map, in whole world units, to the sender's team or to everyone. */
  | { t: "mark"; team: boolean; kind: MarkKind; at: [number, number] }
  | { t: "leave" }
  /**
   * Sent every second. `tick` is how far this game has played; `out`, that this player's part in the match is over;
   * `result`, once the match is decided: the side that won, or "draw".
   */
  | { t: "ping"; id: number; tick?: number; out?: boolean; result?: "blue" | "red" | "draw" };

export type ServerMessage =
  | { t: "welcome"; match_id: string; slot: number; token: string; settings: MatchSettings; players: PlayerInfo[] }
  | { t: "players"; players: PlayerInfo[] }
  | { t: "start"; settings: MatchSettings; players: PlayerInfo[]; turn_ms: number; hash_every: number }
  /** The host changed the match. */
  | { t: "setup"; settings: MatchSettings }
  /** The player this is sent to has this seat now. */
  | { t: "seated"; slot: number }
  | { t: "turn"; turn: number; commands: TurnEntry[] }
  | { t: "catchup"; turns: { turn: number; commands: TurnEntry[] }[]; next_turn: number; round: number }
  /** Everyone's world was the same after this tick. */
  | { t: "checked"; tick: number }
  /**
   * The worlds differ after this tick. Every game goes back to the last checked tick and plays
   * on from there by the relay's log, sending its checksums again with this `round`. `lasting`
   * says that this has been tried and they differ still.
   */
  | { t: "desync"; tick: number; checksums: { slot: number; checksum: string }[]; round: number; lasting: boolean }
  | { t: "ended"; reason: string }
  | { t: "error"; message: string }
  | { t: "pong"; id: number }
  /** The match is paused until these players come back, or until each one's wait runs out. */
  | { t: "paused"; waiting: { slot: number; name: string; seconds_left: number; why: WaitReason }[] }
  /** The match goes on: everyone is back, or the wait for those still away ran out. */
  | { t: "resumed" }
  /** The clock runs slower than normal for these players, whose games cannot keep up; none, at normal speed. */
  | { t: "pace"; slowed_for: { slot: number; name: string }[] }
  /** The match starts in this many seconds, or (null) the countdown stopped. */
  | { t: "countdown"; seconds: number | null }
  /** A rematch exists, with the same seats (and tokens) as this match; `asked` are the players who asked. */
  | { t: "rematch"; match_id: string; asked: number[] }
  /** The result counted for both players' ratings (src/players.ts), and what it did to them. */
  | { t: "rated"; changes: { slot: number; before: number; after: number }[] }
  /** Chat and pings, sent to the sender too, so that everyone sees them in the same order. */
  | { t: "chat"; slot: number; team: boolean; text: string }
  | { t: "mark"; slot: number; team: boolean; kind: MarkKind; at: [number, number] }
  /** How many people are watching the match, to its players. */
  | { t: "watchers"; count: number }
  /** To a watcher: the turn the players are at, how many turns later a watcher is sent each, whether the match waits for a player now, and whether all of it has been played. */
  | { t: "live"; turn: number; behind: number; paused: boolean; over: boolean }
  /** To a watcher: the players' checksum after each of these ticks, before the turns that lead there. */
  | { t: "sums"; sums: [number, string][] };

/** The most of one player's commands in a turn: the rest go in the next ones, up to MAX_QUEUED. */
export const MAX_COMMANDS_PER_TURN = 256;
export const MAX_QUEUED = 4096;
/** The largest message accepted. */
export const MAX_MESSAGE_BYTES = 64 * 1024;
