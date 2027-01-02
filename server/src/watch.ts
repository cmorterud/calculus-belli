// Watching a match that is being played. Watchers are sent the same turns the players were, a few
// minutes late (WATCH_BEHIND), so that nobody can use them to see what the other side is doing now.
// Their game plays the match from those turns, as the players' games do.
//
// They take no seat, hold up no clock, and nothing they send reaches the players: the match's own
// code (src/match.ts) never sees their sockets. They cost next to nothing while a match is played:
// its object is awake for the players, and what it sends out is free. Once the match is over, or nobody
// plays it any more, they are sent the rest of it and let go.

import { HASH_EVERY, PROTOCOL, TURN_MS, WATCH_EVERY, WATCH_PING, WATCH_PONG, WATCHER_SLOT, type ClientMessage, type MatchSettings, type PlayerInfo, type ServerMessage } from "./protocol";

/** The most who can watch one match. */
export const MOST_WATCHERS = 200;
/** What marks a watcher's socket, for when the object has been put away and is woken. */
export const WATCHER_TAG = "watch";
/** The most turns with orders in one message, so that a long match is not one very long one. */
const ROWS = 500;
/** A connection whose pings stopped this long ago is closed. They come every 3 s. */
const DEAD_MS = 60_000;

/** What the match tells of itself. */
export interface Watched {
  id: string;
  settings: MatchSettings;
  players: PlayerInfo[];
  phase: "waiting" | "running" | "ended";
  /** The turn the players are at, and the first that watchers may not have yet. */
  turn: number;
  until: number;
  behind: number;
  /** The match waits for one of its players, so that no turns come for now. */
  paused: boolean;
  /** Why no more turns will ever come, once none will. */
  over: string | null;
}

/** What it needs of the match. */
interface Source {
  now(): Watched;
  /** The turns with orders from `from` up to `until`, at most `most` of them, in order, each's orders as JSON. */
  turns(from: number, until: number, most: number): { turn: number; commands: string }[];
  /** The checksums every player's game agreed on, of the ticks after `from` and up to `until`. */
  sums(from: number, until: number): [number, string][];
  /** How many watch has changed. */
  counted(count: number): void;
}

/** What a watcher's socket keeps while the object is put away: the first turn it lacks, once it has said hello. */
interface Kept {
  from: number | null;
}

export class Watchers {
  private sockets = new Map<WebSocket, Kept>();
  private counted = 0;

  constructor(private ctx: DurableObjectState, private source: Source) {
    // Answered without waking this object, so that watchers waiting for a match to start cost nothing.
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair(WATCH_PING, WATCH_PONG));
  }

  /** Takes back a socket kept while the object was put away. */
  wake(socket: WebSocket) {
    this.sockets.set(socket, (socket.deserializeAttachment() as Kept | null) ?? { from: null });
    this.counted = this.count();
  }

  has(socket: WebSocket): boolean {
    return this.sockets.has(socket);
  }

  /** How many are watching. */
  count(): number {
    return [...this.sockets.values()].filter((each) => each.from !== null).length;
  }

  join(request: Request): Response {
    if (request.headers.get("Upgrade") !== "websocket") return new Response("expected a WebSocket", { status: 426 });
    const [client, server] = Object.values(new WebSocketPair());
    this.closeDead();
    if (this.sockets.size >= MOST_WATCHERS) {
      server.accept();
      server.send(JSON.stringify({ t: "error", message: "as many people as can are watching this match already" } satisfies ServerMessage));
      server.close(4004, "too many watchers");
      return new Response(null, { status: 101, webSocket: client });
    }
    this.ctx.acceptWebSocket(server, [WATCHER_TAG]);
    this.sockets.set(server, { from: null });
    return new Response(null, { status: 101, webSocket: client });
  }

  /** All a watcher says is hello: anything else is left unread. */
  receive(socket: WebSocket, data: string | ArrayBuffer) {
    if (typeof data !== "string" || data.length > 1024) return;
    let hello: ClientMessage;
    try {
      hello = JSON.parse(data);
    } catch {
      return;
    }
    if (hello?.t !== "hello") return;
    const now = this.source.now();
    if (hello.protocol !== PROTOCOL || hello.version !== now.settings.version) {
      this.send(socket, { t: "error", message: "this match is played in another version of the game. Reload the page, or update the desktop game. If that does not help, the match began before the game last changed, and can no longer be watched" });
      this.close(socket, 4000, "version mismatch");
      return;
    }
    const kept = { from: Number.isInteger(hello.from) ? Math.max(0, hello.from!) : 0 };
    this.sockets.set(socket, kept);
    this.keep(socket, kept);
    if (now.over !== null && now.turn === 0) {
      this.send(socket, { t: "error", message: "the match ended before it began" });
      this.close(socket, 4001, "never played");
      return;
    }
    this.send(socket, { t: "welcome", match_id: now.id, slot: WATCHER_SLOT, token: "", settings: now.settings, players: seen(now) });
    if (now.phase !== "waiting") this.send(socket, startOf(now));
    this.feed();
    this.tellCount();
  }

  /** What the players are told before the match starts. */
  broadcast(message: ServerMessage) {
    const text = JSON.stringify(message);
    for (const [socket, { from }] of [...this.sockets]) if (from !== null) this.sendText(socket, text);
  }

  started() {
    this.broadcast(startOf(this.source.now()));
    this.feed();
  }

  /** After each turn: sends what may be seen by now, once every WATCH_EVERY turns. */
  turned(turn: number) {
    if (this.sockets.size > 0 && turn % WATCH_EVERY === 0) this.feed();
  }

  /** Sends every watcher the turns they lack and may have, and lets them go if those were the last. */
  feed() {
    if (this.sockets.size === 0) return;
    const now = this.source.now();
    if (now.phase === "waiting") return;
    this.closeDead();
    // Nearly all of them lack the same turns, which are then read and written out once.
    const ready = new Map<number, string[]>();
    const live = JSON.stringify({ t: "live", turn: now.turn, behind: now.behind, paused: now.paused, over: now.over !== null } satisfies ServerMessage);
    for (const [socket, kept] of [...this.sockets]) {
      if (kept.from === null) continue;
      this.sendText(socket, live);
      if (kept.from < now.until) {
        if (!ready.has(kept.from)) ready.set(kept.from, this.messages(kept.from, now.until));
        for (const text of ready.get(kept.from)!) this.sendText(socket, text);
        kept.from = now.until;
      }
      if (now.over === null) continue;
      this.send(socket, { t: "ended", reason: now.over });
      this.close(socket, 1000, "the match is over");
    }
    this.tellCount();
  }

  /** The turns from `from` up to `until`, as messages. Their orders go out as they were stored, unread. */
  private messages(from: number, until: number): string[] {
    const messages: string[] = [];
    // The checksums go first, so that a game has each before it plays that far.
    const sums = this.source.sums(from, until);
    if (sums.length > 0) messages.push(JSON.stringify({ t: "sums", sums } satisfies ServerMessage));
    for (let next = from; next < until; ) {
      const rows = this.source.turns(next, until, ROWS);
      next = rows.length < ROWS ? until : rows[rows.length - 1].turn + 1;
      messages.push(`{"t":"catchup","turns":[${rows.map((row) => `{"turn":${row.turn},"commands":${row.commands}}`).join()}],"next_turn":${next},"round":0}`);
    }
    return messages;
  }

  /** The object is starting again: a watcher comes back at once, and says how far it has got. */
  restarted() {
    for (const socket of [...this.sockets.keys()]) this.close(socket, 4006, "the relay restarted");
  }

  closeAll(reason: string) {
    for (const socket of [...this.sockets.keys()]) this.close(socket, 1000, reason);
  }

  /** A socket has closed. */
  gone(socket: WebSocket) {
    if (this.sockets.delete(socket)) this.tellCount();
  }

  private closeDead() {
    const now = Date.now();
    for (const [socket, { from }] of [...this.sockets]) {
      const heard = this.ctx.getWebSocketAutoResponseTimestamp(socket);
      if (from !== null && heard && now - heard.getTime() > DEAD_MS) this.close(socket, 4003, "nothing heard");
    }
  }

  private tellCount() {
    const count = this.count();
    if (count === this.counted) return;
    this.counted = count;
    this.source.counted(count);
  }

  private keep(socket: WebSocket, kept: Kept) {
    try {
      socket.serializeAttachment(kept);
    } catch {}
  }

  private close(socket: WebSocket, code: number, reason: string) {
    this.sockets.delete(socket);
    try {
      socket.close(code, reason);
    } catch {}
  }

  private send(socket: WebSocket, message: ServerMessage) {
    this.sendText(socket, JSON.stringify(message));
  }

  private sendText(socket: WebSocket, text: string) {
    try {
      socket.send(text);
    } catch {
      this.sockets.delete(socket);
    }
  }
}

function startOf(now: Watched): ServerMessage {
  return { t: "start", settings: now.settings, players: seen(now), turn_ms: TURN_MS, hash_every: HASH_EVERY };
}

/** The players as a watcher is told of them: while they play, not who has dropped out or left by now,
 *  which has yet to happen for a watcher. */
function seen({ phase, players }: Watched): PlayerInfo[] {
  if (phase === "waiting") return players;
  return players.map((player) => ({ ...player, connected: true, ready: true, ai: false, left: false }));
}
