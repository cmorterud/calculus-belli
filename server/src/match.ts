// One online match: the players' WebSockets, the turn clock, the turn log and the desync check.
//
// The relay keeps the time. Every TURN_MS it closes the current turn with whatever orders have
// arrived and sends it to everyone, so a far-away player never holds up the others: their orders
// simply land in a later turn. Clients run tick N only once they have turn N. A player who drops
// out, or whose game cannot keep up, does hold the clock up, for a while (`waitForPlayers`).

import { DurableObject } from "cloudflare:workers";
import { accountOf } from "./accounts";
import { anyWords, nameOf } from "./names";
import { mapOf, type Account, type Change } from "./players";
import {
  CAUGHT_UP,
  DEAD_MS,
  HASH_EVERY,
  HOLD_BEHIND,
  MARK_KINDS,
  MAX_CHAT_CHARS,
  MAX_COMMANDS_PER_TURN,
  MAX_MESSAGE_BYTES,
  MAX_QUEUED,
  MAX_TALK,
  MAX_WAIT_MS,
  COUNTDOWN_MS,
  FACTION_IDS,
  MOST_PLAYERS,
  MOST_SETTINGS,
  PAUSE_GRACE_MS,
  PROTOCOL,
  startsOf,
  RECONNECT_WAIT_MS,
  SILENT_MS,
  SLOW_BEHIND,
  SLOWEST,
  TALK_WINDOW_MS,
  TEAM_SIZES,
  WAITING_SEAT_MS,
  TURN_MS,
  WATCH_BEHIND,
  computerOf,
  factionOf,
  type ClientMessage,
  type Computer,
  type MatchSettings,
  type PlayerInfo,
  type ServerMessage,
  type TurnEntry,
  type WaitReason,
} from "./protocol";
import { settle, winnerOf, type Claim, type Gone, type Result } from "./results";
import { WATCHER_TAG, Watchers, type Watched } from "./watch";

export interface Env {
  MATCH: DurableObjectNamespace<import("./match").Match>;
  LOBBY: DurableObjectNamespace<import("./lobby").Lobby>;
  WORLD: DurableObjectNamespace<import("./world").WorldTally>;
  CRASHES: DurableObjectNamespace<import("./crashes").CrashLog>;
  COUNTS: DurableObjectNamespace<import("./counts").PlayerCounts>;
  QUICK: DurableObjectNamespace<import("./quick").QuickMatch>;
  PLAYERS: DurableObjectNamespace<import("./players").Players>;
  /** The website's files. */
  ASSETS?: Fetcher;
  /** The secret that reads the crash list (src/crashes.ts). Without it nobody can. */
  CRASH_LIST_KEY?: string;
  /** This site's ID and secret at Google and at Discord (src/accounts.ts), set by hand: server/README.md. */
  GOOGLE_CLIENT_ID?: string;
  GOOGLE_CLIENT_SECRET?: string;
  DISCORD_CLIENT_ID?: string;
  DISCORD_CLIENT_SECRET?: string;
  /** "on" stands in for the site's accounts.json, which is what turns accounts on; for tests. */
  ACCOUNTS?: string;
  /** The site's address, where it is not the one a request names; for tests. */
  SITE_ORIGIN?: string;
  /** Stands in for Google and Discord; for tests. */
  SIGN_IN_AT?: string;
  /** Overrides RECONNECT_WAIT_MS, in milliseconds; for tests (`wrangler dev --var`). */
  RECONNECT_WAIT_MS?: string;
  /** Overrides COUNTDOWN_MS, in milliseconds; for tests. */
  COUNTDOWN_MS?: string;
  /** Overrides RESULT_MS, in milliseconds; for tests. */
  RESULT_MS?: string;
  /** Overrides KEPT_MS, in milliseconds; for tests. */
  KEPT_MS?: string;
  /** Overrides WATCH_BEHIND, in turns; for tests. */
  WATCH_BEHIND?: string;
  /** Overrides how many matches an address may open in a minute (src/lobby.ts); for tests. */
  OPENED_PER_MINUTE?: string;
  /** The same for an hour. */
  OPENED_PER_HOUR?: string;
  /** Stands in for the site's quick-match.json (src/quick.ts), which is what turns Quick Match on; for tests. */
  QUICK_MATCH?: string;
  /** Overrides OFFER_MS (src/quick.ts), in milliseconds; for tests. */
  OFFER_MS?: string;
  /** Overrides ARRIVE_MS, in milliseconds; for tests. */
  ARRIVE_MS?: string;
}

type Phase = "new" | "waiting" | "running" | "ended";

interface Seat {
  slot: number;
  name: string;
  token: string;
  /** None for a seat from before players picked one: the first faction. */
  faction?: string;
  left: boolean;
  ready?: boolean;
  /** The seat is an AI's, and no player's. */
  computer?: Computer;
  /** They set the match up in the lobby (`MatchSettings.lobby`). */
  host?: boolean;
  /** The AI commands this seat's units (`Handover`). */
  ai?: boolean;
  /** How long the match has waited for this player in all, in milliseconds. */
  waited?: number;
  /** Their part in the match is over: they are out of it, or it has been decided. */
  out?: boolean;
  /** Their account, if they had signed in when the match started (src/players.ts). */
  account?: string;
  /** When they went, while they are gone. */
  gone?: Gone;
  /** How their game says the match came out. */
  claim?: Claim;
}

/** What the relay knows of a player's game, from its pings. A game from before pings has none. */
interface Link {
  heard: number;
  /** How far it has played. */
  tick: number;
  /** It has yet to catch up since it connected, or since the match started. */
  settling: boolean;
  /** The match has waited for it to catch up as long as it will, for now. */
  excused: boolean;
}

/** A player the match waits for. */
interface Awaited {
  slot: number;
  why: WaitReason;
  secondsLeft: number;
}

interface Meta {
  id: string;
  name: string;
  settings: MatchSettings;
  phase: Phase;
  seats: Seat[];
  nextTurn: number;
  createdAt: number;
  /** When it ended. Matches that ended before 29 December 2026 may have none. */
  endedAt?: number;
  /** Why it did. None for matches that ended before January 2027. */
  reason?: string;
  /** The rematch's id, once someone has asked for one, and who has. */
  rematch?: { id: string; asked: number[] };
  /** Decided a while ago, its clock stopped, and only the result still on somebody's screen (`rest`). */
  resting?: boolean;
  /** Made by Quick Match (src/quick.ts), for two strangers: it ends if either fails to arrive. */
  quick?: boolean;
  /** One game said the match was over where another played on: there is no telling which is right. */
  contested?: boolean;
  /** How it came out, once that is settled (src/results.ts). */
  result?: Result;
  /** What that did to the players' ratings. */
  changes?: Change[];
  /** The result has yet to reach the players' accounts. */
  unrecorded?: boolean;
}

/** How many turns the clock may run back to back to catch up after a stall. */
const MAX_CATCH_UP = 10;
/** A match nobody is connected to ends after this long. */
const ABANDON_MS = 5 * 60 * 1000;
/** Quick Match's players have this long to load the game and get into their match. */
const ARRIVE_MS = 90 * 1000;
/** Why a Quick Match ends before it starts. */
const NO_SHOW = "the other player did not arrive";
/** Why a watcher is sent no more of a match that somebody has won. */
const DECIDED = "it was decided";
/** A match is deleted, names and orders and all, this long after it ended. The privacy page
 *  (assets/web/privacy.html) says so. */
const KEPT_MS = 30 * 24 * 60 * 60 * 1000;
/** How often a paused clock looks again at who is back. */
const PAUSE_CHECK_MS = 250;
/** A turn's number is stored at least every this many turns, and after a restart the match goes on
 *  this many later. */
const TURNS_PER_SAVE = 20;
/** A result that could not be put in the players' accounts is tried again this much later. */
const RECORD_AGAIN_MS = 10 * 60 * 1000;
/** Once a match is decided its clock runs on this long, for the end to be watched. */
const RESULT_MS = 3 * 60 * 1000;

/** What a player's WebSocket keeps for when this object has been put away and is woken (`sockets`). */
interface Kept {
  /** Null until it has said hello. */
  slot: number | null;
  pings: boolean;
  /** Who was signed in on the page that opened it. */
  account?: Account;
}

export class Match extends DurableObject<Env> {
  private meta: Meta | null = null;
  /**
   * Cloudflare holds these (hibernation), so that a waiting room, or a result left on the screen,
   * uses none of the time this object is allowed or billed for. Whoever is there is read back from
   * them in the constructor. A match being played has its clock's timer, and stays in memory.
   */
  private sockets = new Map<WebSocket, number | null>();
  /** Each player's orders for the coming turns. */
  private pending = new Map<number, unknown[]>();
  /** Changes of command for the next turn, which go ahead of the orders. */
  private handovers: TurnEntry[] = [];
  /** How many orders each player's game has sent since it started, to know those sent again. */
  private received = new Map<number, number>();
  /** The first turn past those a restart would know of, from `meta` or from the orders stored. */
  private stored = 0;
  /** Turns whose orders could not be stored: the account has used up its writes for the day. */
  private unstored = new Map<number, string>();
  /** Since when the match has been decided, while it is. */
  private decidedAt = 0;
  /** Checksums still to compare, by tick and slot, and those everyone agreed on. */
  private hashes = new Map<number, Map<number, string>>();
  private agreed = new Map<number, string>();
  /** How often the worlds have been found to differ, and where last (`desync`). */
  private round = 0;
  private desyncAt = -1;
  /** Going back did not help: the games play different matches, and there is no use comparing them. */
  private parted = false;
  private timer: ReturnType<typeof setTimeout> | null = null;
  /** When the next turn closes. */
  private due = 0;
  /** What each connected player's game last said of itself, for those that ping. */
  private links = new Map<number, Link>();
  /** Seats whose player dropped out mid-match without leaving, and since when. */
  private absent = new Map<number, number>();
  /** Since when the match has waited for each player whose game is far behind. */
  private behindSince = new Map<number, number>();
  private lastCheck = 0;
  /** Who the clock is paused for, as last told to everyone; empty while it runs. */
  private pausedFor = "";
  /** Who it runs slowly for, as last told. */
  private slowedFor = "";
  /** When each player last sent chat or pings, within TALK_WINDOW_MS, to hold back a flood. */
  private talked = new Map<number, number[]>();
  /** The rematch, while it is being made. */
  private makingRematch: Promise<void> | null = null;
  /** The countdown to the start, while one runs. */
  private countdown: ReturnType<typeof setTimeout> | null = null;
  /** Who watches the match, a few minutes behind. They are in none of the above. */
  private watchers: Watchers;

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    this.watchers = new Watchers(ctx, {
      now: () => this.watched(),
      turns: (from, until, most) => this.rows(from, until, most),
      sums: (from, until) => [...this.agreed].filter(([tick]) => tick > from && tick <= until).sort(([a], [b]) => a - b),
      counted: (count) => this.broadcast({ t: "watchers", count }),
    });
    ctx.blockConcurrencyWhile(async () => {
      // Only read here: an object that is asked for but holds no match must store nothing.
      this.meta = (await ctx.storage.get<Meta>("meta")) ?? null;
      this.wake();
      if (this.meta?.phase === "running" && !this.meta.resting) await this.restarted(this.meta);
      // A countdown under way went with the memory it was in.
      if (this.meta?.phase === "waiting") this.checkCountdown();
      // A stored match always has an alarm set, which in the end deletes it. Those from before
      // matches were deleted have none until they are next woken (`tidy`).
      if (this.meta && (await ctx.storage.getAlarm()) === null) await ctx.storage.setAlarm(this.deleteAt(this.meta));
    });
  }

  /** Finds who is connected, after Cloudflare has put this object away and kept their sockets. */
  private wake() {
    for (const socket of this.ctx.getWebSockets()) {
      if (socket.readyState !== WebSocket.OPEN) continue;
      if (this.ctx.getTags(socket).includes(WATCHER_TAG)) {
        this.watchers.wake(socket);
        continue;
      }
      const kept = socket.deserializeAttachment() as Kept | null;
      this.sockets.set(socket, kept?.slot ?? null);
      if (kept?.pings && kept.slot !== null) this.links.set(kept.slot, { heard: Date.now(), tick: 0, settling: true, excused: false });
    }
  }

  /**
   * Picks up a match that was being played when the relay restarted, as it does whenever the
   * website is published. `meta` may be some turns old, and a turn's number must never be used
   * twice, so the match goes on past every turn that can have been sent; the turns between had
   * no orders. Everyone is away until they connect again.
   */
  private async restarted(meta: Meta) {
    // Cloudflare may have kept their sockets, but what each game had been sent is not known here.
    // A game that loses its connection comes back at once, and says how far it has got.
    for (const socket of this.sockets.keys()) socket.close(4006, "the relay restarted");
    this.sockets.clear();
    this.links.clear();
    this.watchers.restarted();
    const logged = this.ctx.storage.sql.exec<{ last: number | null }>("SELECT MAX(turn) AS last FROM turns").one().last ?? -1;
    meta.nextTurn = Math.max(meta.nextTurn, logged + 1) + TURNS_PER_SAVE;
    for (const seat of meta.seats) {
      if (seat.left || seat.computer) continue;
      this.absent.set(seat.slot, Date.now());
      this.went(seat);
    }
    await this.save();
    await this.ctx.storage.setAlarm(Date.now() + ABANDON_MS);
  }

  async fetch(request: Request): Promise<Response> {
    const url = new URL(request.url);
    const path = url.pathname.split("/").pop();
    if (path === "init" && request.method === "POST") return this.init(await request.json());
    if (!this.meta) return json({ error: "no such match" }, 404);
    if (path === "ws") return this.join(request);
    if (path === "watch") return this.watchers.join(request);
    if (path === "replay") return json(this.replay());
    return json(this.summary());
  }

  /** Sets the match up, once, for whoever created it; a rematch comes with its seats taken. */
  private async init(body: { id: string; name: string; settings: MatchSettings; seats?: Seat[]; quick?: boolean }): Promise<Response> {
    if (this.meta) return json({ error: "match exists" }, 409);
    const seats = (body.seats ?? []).map((s) => ({ slot: s.slot, name: s.name, token: s.token, faction: factionOf(s.faction), left: false, ready: false, computer: s.computer, host: s.host, account: s.account })).sort((a, b) => a.slot - b.slot);
    this.ctx.storage.sql.exec("CREATE TABLE IF NOT EXISTS turns (turn INTEGER PRIMARY KEY, commands TEXT NOT NULL)");
    this.meta = { id: body.id, name: body.name, settings: body.settings, phase: "waiting", seats, nextTurn: 0, createdAt: Date.now(), ...(body.quick ? { quick: true } : {}) };
    await this.save();
    // For a match that nobody ever joins, or that one of a Quick Match's two does not.
    await this.ctx.storage.setAlarm(body.quick ? Date.now() + (Number(this.env.ARRIVE_MS) || ARRIVE_MS) : this.deleteAt(this.meta));
    return json(this.summary());
  }

  summary() {
    const meta = this.meta!;
    return { id: meta.id, name: meta.name, settings: meta.settings, phase: meta.phase, players: this.players(), capacity: this.capacity(), turn: meta.nextTurn, behind: this.behind(), over: this.over() !== null, watchers: this.watchers.count(), ...(meta.result ? { result: meta.result } : {}) };
  }

  private capacity(): number {
    return 2 * Math.max(1, this.meta!.settings.per_team);
  }

  private players(): PlayerInfo[] {
    return this.meta!.seats.map((seat) => ({ slot: seat.slot, name: seat.name, faction: seat.faction ?? FACTION_IDS[0], connected: !!seat.computer || this.isHere(seat.slot), ready: !!seat.computer || !!seat.ready, ai: !!seat.ai, left: seat.left, computer: seat.computer, host: seat.host }));
  }

  private join(request: Request): Response {
    if (request.headers.get("Upgrade") !== "websocket") return new Response("expected a WebSocket", { status: 426 });
    const pair = new WebSocketPair();
    const [client, server] = [pair[0], pair[1]];
    this.ctx.acceptWebSocket(server);
    server.serializeAttachment({ slot: null, pings: false, account: accountOf(request) } satisfies Kept);
    this.sockets.set(server, null);
    return new Response(null, { status: 101, webSocket: client });
  }

  async webSocketMessage(socket: WebSocket, data: string | ArrayBuffer) {
    if (this.watchers.has(socket)) return this.watchers.receive(socket, data);
    // One that has been replaced or closed can still have messages on their way.
    if (!this.sockets.has(socket)) return;
    await this.receive(socket, data).catch((error) => this.send(socket, { t: "error", message: String(error) }));
  }

  webSocketClose(socket: WebSocket) {
    try {
      socket.close();
    } catch {}
    this.watchers.gone(socket);
    this.disconnect(socket);
  }

  webSocketError(socket: WebSocket) {
    this.watchers.gone(socket);
    this.disconnect(socket);
  }

  private async receive(socket: WebSocket, data: string | ArrayBuffer) {
    if (typeof data !== "string" || data.length > MAX_MESSAGE_BYTES) {
      this.send(socket, { t: "error", message: "messages are JSON text under 64 KiB" });
      return;
    }
    const message = JSON.parse(data) as ClientMessage;
    const slot = this.sockets.get(socket) ?? null;
    if (message.t === "hello") return this.hello(socket, message);
    if (message.t === "ping") {
      this.send(socket, { t: "pong", id: message.id });
      if (slot !== null) this.heard(slot, message);
      return;
    }
    if (slot === null) return this.send(socket, { t: "error", message: "say hello first" });
    switch (message.t) {
      case "orders":
        return this.orders(slot, message.commands, message.seq);
      case "hash":
        return this.hash(slot, message.tick, message.checksum, message.round ?? 0);
      case "log":
        if (Number.isInteger(message.from)) this.send(socket, this.catchup(message.from));
        return;
      case "ready":
        return this.ready(slot, !!message.ready);
      case "faction":
        return this.pickFaction(slot, message.faction);
      case "setup":
        return this.setUp(slot, message);
      case "move":
        return this.move(slot, message.slot);
      case "rematch":
        return this.askRematch(slot);
      case "chat":
        return this.chat(slot, message);
      case "mark":
        return this.mark(slot, message);
      case "leave":
        return this.leave(slot, socket);
    }
  }

  private async hello(socket: WebSocket, hello: Extract<ClientMessage, { t: "hello" }>) {
    const meta = this.meta!;
    if (hello.protocol !== PROTOCOL || hello.version !== meta.settings.version || (meta.settings.lobby && !hello.lobby)) {
      this.send(socket, { t: "error", message: "this match was started in another version of the game. Everyone needs the newest one: reload the page, or update the desktop game, then start a new match" });
      socket.close(4000, "version mismatch");
      return;
    }
    // A player coming back takes their seat again, and catches up from the log.
    let seat = hello.token ? meta.seats.find((s) => s.token === hello.token) : undefined;
    if (!seat) {
      if (meta.phase !== "waiting" || meta.seats.length >= this.capacity()) {
        this.send(socket, { t: "error", message: meta.phase === "ended" ? "the match is over" : "the match is full" });
        socket.close(4001, "full");
        return;
      }
      // The lowest free seat: one freed by a player who left the waiting room is taken again.
      let slot = 0;
      while (meta.seats.some((s) => s.slot === slot)) slot++;
      seat = { slot, name: meta.settings.strangers ? nameOf(anyWords()) : String(hello.name || "Player").slice(0, 32), token: crypto.randomUUID(), faction: factionOf(hello.faction), left: false, ready: false };
      meta.seats.push(seat);
      this.settleSeats();
      await this.save();
    }
    for (const [other, slot] of this.sockets) {
      if (slot === seat.slot && other !== socket) {
        this.sockets.delete(other);
        other.close(4002, "replaced by a new connection");
      }
    }
    this.sockets.set(socket, seat.slot);
    const account = (socket.deserializeAttachment() as Kept | null)?.account;
    socket.serializeAttachment({ slot: seat.slot, pings: Number.isInteger(hello.from), account } satisfies Kept);
    // Whoever they are as the match starts is who it counts for: nobody signs in once they are
    // winning, or out once they are losing.
    if (meta.phase === "waiting" && seat.account !== account?.id) {
      seat.account = account?.id;
      await this.save();
    }
    this.absent.delete(seat.slot);
    delete seat.gone;
    const from = Number.isInteger(hello.from) ? Math.max(0, hello.from!) : null;
    if (from === null) this.links.delete(seat.slot);
    else this.links.set(seat.slot, { heard: Date.now(), tick: Math.min(from, meta.nextTurn), settling: true, excused: false });
    // A game starting afresh counts its orders from none again.
    if (!from) this.received.delete(seat.slot);
    if (seat.left && meta.phase === "running") seat.left = false;
    this.send(socket, { t: "welcome", match_id: meta.id, slot: seat.slot, token: seat.token, settings: meta.settings, players: this.players() });
    if (meta.phase === "running") {
      this.send(socket, this.startMessage());
      this.send(socket, this.catchup(from ?? 0));
      // A game that does not say how far it has played has its units back at once.
      if (from === null) this.handOver(seat, false);
      this.broadcast({ t: "players", players: this.players() });
      if (meta.rematch) this.send(socket, { t: "rematch", match_id: meta.rematch.id, asked: meta.rematch.asked });
      if (meta.changes?.length) this.send(socket, { t: "rated", changes: meta.changes });
      if (this.watchers.count() > 0) this.send(socket, { t: "watchers", count: this.watchers.count() });
      this.runClock();
    } else {
      this.broadcast({ t: "players", players: this.players() });
      this.checkCountdown();
      await this.tellLobby();
    }
  }

  private async ready(slot: number, ready: boolean) {
    const seat = this.meta!.seats.find((s) => s.slot === slot);
    if (!seat || this.meta!.phase !== "waiting" || !!seat.ready === ready) return;
    seat.ready = ready;
    await this.save();
    this.broadcast({ t: "players", players: this.players() });
    this.checkCountdown();
  }

  /** Whoever changes their faction is no longer ready, so that nobody switches as the match starts. */
  private async pickFaction(slot: number, asked: unknown) {
    const seat = this.meta!.seats.find((s) => s.slot === slot);
    const faction = factionOf(asked);
    if (!seat || !faction || this.meta!.phase !== "waiting" || faction === (seat.faction ?? FACTION_IDS[0])) return;
    seat.faction = faction;
    seat.ready = false;
    this.checkCountdown();
    await this.save();
    this.broadcast({ t: "players", players: this.players() });
  }

  /** Puts the seats in order, and sees to it that a match in the lobby has a host: the first player, once the last has gone. */
  private settleSeats() {
    const { seats, settings } = this.meta!;
    seats.sort((a, b) => a.slot - b.slot);
    if (!settings.lobby || seats.some((s) => s.host)) return;
    const next = seats.find((s) => !s.computer && this.isHere(s.slot)) ?? seats.find((s) => !s.computer);
    if (next) next.host = true;
  }

  /** Whether a match can be changed now: in the lobby, before it starts. */
  private isOpen(): boolean {
    const { phase, settings, quick } = this.meta!;
    return phase === "waiting" && !!settings.lobby && !quick;
  }

  /**
   * The host changes the match: what it is played on, how many seats it has, and which are AIs'.
   * What cannot be is left as it was, and everyone is sent how the match then stands, so a page
   * that asked for it shows the truth again.
   */
  private async setUp(slot: number, asked: Extract<ClientMessage, { t: "setup" }>) {
    const meta = this.meta!;
    if (!this.isOpen() || !meta.seats.find((s) => s.slot === slot)?.host) return;
    const settings = { ...meta.settings };
    if (asked.map !== undefined && asked.map !== null) {
      settings.map = asked.map;
      delete settings.starts;
    }
    if (typeof asked.fog === "boolean") settings.fog = asked.fog;
    if (Number.isSafeInteger(asked.seed) && asked.seed! >= 0) settings.seed = asked.seed!;
    if (JSON.stringify(settings).length <= MOST_SETTINGS) meta.settings = settings;
    const wanted = asked.per_team;
    if (TEAM_SIZES.includes(wanted!) && wanted !== meta.settings.per_team) this.resize(wanted!);
    if (asked.starts !== undefined) {
      const starts = startsOf(asked.starts, this.capacity());
      if (starts || asked.starts === null) meta.settings = { ...meta.settings, starts };
    }
    for (const change of Array.isArray(asked.seats) ? asked.seats.slice(0, MOST_PLAYERS) : []) this.changeSeat(change);
    await this.changed();
  }

  /** Gives the match this many players a side, unless more than that have joined it. */
  private resize(per: number) {
    const meta = this.meta!;
    const before = Math.max(1, meta.settings.per_team);
    if (meta.seats.filter((s) => !s.computer).length > per * 2) return;
    const seats: (Seat | undefined)[] = Array(per * 2).fill(undefined);
    const homeless: Seat[] = [];
    // Everyone keeps their side and their place on it, where there still is one.
    for (const seat of meta.seats) {
      const place = seat.slot % before;
      if (place < per) seats[seat.slot < before ? place : per + place] = seat;
      else if (!seat.computer) homeless.push(seat);
    }
    // Players take an AI's seat or a free one: on their own side if it has one.
    for (const seat of homeless) {
      const blue = seat.slot < before;
      const free = seats.map((s, at) => ({ at, taken: !!s && !s.computer })).filter(({ taken }) => !taken);
      seats[(free.find(({ at }) => at < per === blue) ?? free[0]).at] = seat;
    }
    // The seats there were not before are AIs', like the last of those there are.
    const like = [...meta.seats].reverse().find((s) => s.computer);
    for (let slot = 0; slot < per * 2; slot++) {
      if (!seats[slot] && slot % per >= before) seats[slot] = computerSeat(slot, like?.computer ?? { level: "easy", strategy: "balanced" }, like?.faction);
    }
    meta.settings = { ...meta.settings, per_team: per, starts: undefined };
    this.reseat(new Map(seats.flatMap((seat, slot) => (seat ? [[seat, slot] as [Seat, number]] : []))));
  }

  private changeSeat(change: { slot?: unknown; computer?: unknown; faction?: unknown } | null) {
    const meta = this.meta!;
    const slot = change?.slot;
    if (!Number.isInteger(slot) || (slot as number) < 0 || (slot as number) >= this.capacity()) return;
    const seat = meta.seats.find((s) => s.slot === slot);
    if (seat?.host) return;
    const computer = change!.computer === undefined ? seat?.computer : computerOf(change!.computer);
    if (change!.computer !== null && !computer) return;
    if (seat && !seat.computer && change!.computer !== undefined) this.turnOut(seat);
    if (seat?.computer && computer) {
      seat.computer = computer;
      seat.name = computerName(computer);
      seat.faction = factionOf(change!.faction) ?? seat.faction;
      return;
    }
    meta.seats = meta.seats.filter((s) => s.slot !== slot);
    if (computer) meta.seats.push(computerSeat(slot as number, computer, factionOf(change!.faction)));
  }

  /** The host gives a player's seat away, or frees it: they are out of the match. */
  private turnOut(seat: Seat) {
    for (const [socket, slot] of [...this.sockets]) {
      if (slot !== seat.slot) continue;
      this.send(socket, { t: "error", message: "the host gave your seat to someone else" });
      this.sockets.delete(socket);
      try {
        socket.close(4005, "turned out");
      } catch {}
    }
    this.links.delete(seat.slot);
  }

  /** A player takes another seat: a free one, or an AI's, which then gets theirs. */
  private async move(from: number, to: unknown) {
    const meta = this.meta!;
    if (!this.isOpen() || !Number.isInteger(to) || (to as number) < 0 || (to as number) >= this.capacity() || to === from) return;
    const there = meta.seats.find((s) => s.slot === to);
    if (there && !there.computer) return;
    this.reseat(new Map(meta.seats.map((s) => [s, s.slot === from ? (to as number) : s === there ? from : s.slot])));
    await this.changed();
  }

  /** Seats everyone anew, and tells those whose seat is another one. Whoever is left out has none. */
  private reseat(slots: Map<Seat, number>) {
    const meta = this.meta!;
    const moved = new Map(meta.seats.filter((s) => slots.has(s) && slots.get(s) !== s.slot).map((s) => [s.slot, slots.get(s)!]));
    const now = (slot: number) => moved.get(slot) ?? slot;
    this.links = new Map([...this.links].map(([slot, link]) => [now(slot), link]));
    this.talked = new Map([...this.talked].map(([slot, times]) => [now(slot), times]));
    meta.seats = [...slots].map(([seat, slot]) => Object.assign(seat, { slot }));
    for (const [socket, slot] of [...this.sockets]) {
      if (slot === null || !moved.has(slot)) continue;
      this.sockets.set(socket, now(slot));
      socket.serializeAttachment({ ...(socket.deserializeAttachment() as Kept), slot: now(slot) } satisfies Kept);
      this.send(socket, { t: "seated", slot: now(slot) });
    }
  }

  /** Tells everyone how a match in the lobby stands after a change, which nobody is ready for yet. */
  private async changed() {
    for (const seat of this.meta!.seats) seat.ready = false;
    this.settleSeats();
    this.checkCountdown();
    await this.save();
    this.broadcast({ t: "setup", settings: this.meta!.settings });
    this.broadcast({ t: "players", players: this.players() });
    await this.tellLobby();
  }

  /**
   * Starts the countdown once every seat is taken by a connected, ready player, and stops it
   * when that stops being so. The match starts when it runs out.
   */
  private checkCountdown() {
    const meta = this.meta!;
    const allReady = () => meta.phase === "waiting" && meta.seats.length === this.capacity() && meta.seats.every((s) => s.computer || (s.ready && this.isHere(s.slot)));
    const go = allReady();
    if (go && !this.countdown) {
      const length = Number(this.env.COUNTDOWN_MS) || COUNTDOWN_MS;
      this.broadcast({ t: "countdown", seconds: Math.ceil(length / 1000) });
      this.countdown = setTimeout(() => {
        this.countdown = null;
        if (allReady()) void this.start();
        else this.checkCountdown();
      }, length);
    } else if (!go && this.countdown) {
      clearTimeout(this.countdown);
      this.countdown = null;
      this.broadcast({ t: "countdown", seconds: null });
    }
  }

  /**
   * Makes the rematch on the first ask: the same players, each in the seat on the other side,
   * with the same tokens, so that each joins it as themselves; the same map, a new seed. Every
   * ask after that tells everyone who wants it.
   */
  private async askRematch(slot: number) {
    const meta = this.meta!;
    if (meta.phase === "waiting") return;
    // Made once, however close together two players ask: the second waits for the first's.
    if (!meta.rematch) await (this.makingRematch ??= this.makeRematch().finally(() => (this.makingRematch = null)));
    if (!meta.rematch) return;
    if (!meta.rematch.asked.includes(slot)) meta.rematch.asked.push(slot);
    await this.save();
    this.broadcast({ t: "rematch", match_id: meta.rematch.id, asked: meta.rematch.asked });
  }

  private async makeRematch() {
    const meta = this.meta!;
    const id = matchIdFor();
    const per = Math.max(1, meta.settings.per_team);
    const other = (s: number) => (s < per ? s + per : s - per);
    const seats = meta.seats.map((s) => ({ slot: other(s.slot), name: s.name, token: s.token, faction: s.faction, left: false, computer: s.computer, host: s.host, account: s.account }));
    const settings = { ...meta.settings, seed: (meta.settings.seed + 1) % 2 ** 53 };
    const made = this.env.MATCH.get(this.env.MATCH.idFromName(id));
    const response = await made.fetch(new Request("https://match/init", { method: "POST", body: JSON.stringify({ id, name: `${meta.name} (rematch)`, settings, seats }) }));
    if (response.ok) meta.rematch = { id, asked: [] };
  }

  // Chat and pings. They pass straight through: they are in no turn, no replay and no storage.

  private chat(slot: number, message: Extract<ClientMessage, { t: "chat" }>) {
    // Without control characters, or the marks that turn text round to disguise it.
    const text = [...String(message.text ?? "").replace(/[\p{Cc}\u2028\u2029\u202a-\u202e\u2066-\u2069]/gu, " ").trim()].slice(0, MAX_CHAT_CHARS).join("");
    if (text && this.mayTalk(slot)) this.tell(slot, { t: "chat", slot, team: !!message.team, text });
  }

  private mark(slot: number, message: Extract<ClientMessage, { t: "mark" }>) {
    const { kind, at } = message;
    if (!MARK_KINDS.includes(kind) || !Array.isArray(at) || at.length !== 2 || !at.every((v) => Number.isInteger(v) && Math.abs(v) < 2 ** 31)) return;
    if (this.mayTalk(slot)) this.tell(slot, { t: "mark", slot, team: !!message.team, kind, at: [at[0], at[1]] });
  }

  /** Whether a player has room for another line or ping; if so, counts it. */
  private mayTalk(slot: number): boolean {
    const now = Date.now();
    const recent = (this.talked.get(slot) ?? []).filter((at) => now - at < TALK_WINDOW_MS);
    const room = recent.length < MAX_TALK;
    if (room) recent.push(now);
    this.talked.set(slot, recent);
    return room;
  }

  /** Sends chat or a ping to everyone, or to the sender's team: the first seats are Blue's. */
  private tell(from: number, message: Extract<ServerMessage, { t: "chat" | "mark" }>) {
    const per = Math.max(1, this.meta!.settings.per_team);
    const blue = from < per;
    this.broadcast(message, (slot) => !message.team || slot < per === blue);
  }

  private startMessage(): ServerMessage {
    return { t: "start", settings: this.meta!.settings, players: this.players(), turn_ms: TURN_MS, hash_every: HASH_EVERY };
  }

  private async start() {
    this.meta!.phase = "running";
    await this.save();
    // Quick Match's, for whoever does not arrive, is no longer wanted.
    if (this.meta!.quick) await this.ctx.storage.setAlarm(Date.now() + this.kept());
    this.broadcast(this.startMessage());
    this.watchers.started();
    await this.tellLobby();
    this.runClock();
  }

  /** What a game says of itself in a ping. */
  private heard(slot: number, ping: Extract<ClientMessage, { t: "ping" }>) {
    const link = this.links.get(slot);
    const seat = this.meta!.seats.find((s) => s.slot === slot);
    if (!link || !seat) return;
    const wasSilent = this.isSilent(slot);
    link.heard = Date.now();
    // Stored, so that a relay that restarts does not wait for them.
    if (!!seat.out !== !!ping.out) {
      seat.out = !!ping.out;
      void this.save();
    }
    if (Number.isInteger(ping.tick)) link.tick = Math.min(ping.tick!, this.meta!.nextTurn);
    this.hearResult(seat, ping);
    if (wasSilent && this.meta!.phase === "waiting") this.checkCountdown();
    if (this.meta!.phase === "running" && this.meta!.nextTurn - link.tick <= CAUGHT_UP) {
      link.settling = false;
      link.excused = false;
      this.handOver(seat, false);
    }
    // One who plays the match again from its start still has it all ahead of them.
    if (this.meta!.resting && !this.decided()) this.runClock();
    if (wasSilent) this.broadcast({ t: "players", players: this.players() });
  }

  /** Whether a player's game pings, and has stopped. */
  private isSilent(slot: number): boolean {
    const link = this.links.get(slot);
    return !!link && Date.now() - link.heard > SILENT_MS;
  }

  /** Since when a silent player counts as away: so that the match waits as soon as it knows. */
  private silentSince(slot: number): number | undefined {
    return this.isSilent(slot) ? this.links.get(slot)!.heard + SILENT_MS - PAUSE_GRACE_MS : undefined;
  }

  /** Whether a player is connected, and their game is heard from. */
  private isHere(slot: number): boolean {
    return [...this.sockets.values()].includes(slot) && !this.isSilent(slot);
  }

  /** Gives a seat's units to the AI, or back to its player, from the next turn on. */
  private handOver(seat: Seat, ai: boolean) {
    if (!!seat.ai === ai) return;
    seat.ai = ai;
    if (ai) this.went(seat);
    else delete seat.gone;
    this.handovers.push({ player: seat.slot, control: ai ? "ai" : "player" });
    this.pending.delete(seat.slot);
    void this.save();
    this.broadcast({ t: "players", players: this.players() });
    void this.checkResult();
  }

  private orders(slot: number, commands: unknown[], seq?: number) {
    if (this.meta!.phase !== "running" || !Array.isArray(commands)) return;
    let fresh = commands;
    if (Number.isInteger(seq)) {
      const received = this.received.get(slot) ?? 0;
      fresh = commands.slice(Math.max(0, received - seq!));
      this.received.set(slot, Math.max(received, seq! + commands.length));
    }
    if (this.meta!.seats.find((s) => s.slot === slot)?.ai) return;
    const queue = this.pending.get(slot) ?? [];
    queue.push(...fresh.slice(0, Math.max(0, MAX_QUEUED - queue.length)));
    this.pending.set(slot, queue);
  }

  /**
   * Compares world checksums as they come. Once every connected player's is in and they are the
   * same, that tick is checked, and a game that plays it later, catching up, is held to it. When
   * two differ, every game goes back to the last checked tick and sends its checksums again, in
   * the next round.
   */
  private hash(slot: number, tick: number, checksum: string, round: number) {
    if (!Number.isInteger(tick) || tick % HASH_EVERY !== 0 || round !== this.round || this.parted) return;
    const agreed = this.agreed.get(tick);
    const seen = this.hashes.get(tick) ?? new Map<number, string>();
    seen.set(slot, String(checksum));
    this.hashes.set(tick, seen);
    const values = new Set(seen.values());
    if (agreed !== undefined) values.add(agreed);
    if (values.size > 1) {
      const lasting = tick <= this.desyncAt;
      this.parted = lasting;
      this.round += 1;
      this.desyncAt = Math.max(this.desyncAt, tick);
      this.hashes.clear();
      // What a game said of the end may have been of a world that is now put right.
      for (const seat of this.meta!.seats) delete seat.claim;
      this.meta!.contested = false;
      this.broadcast({ t: "desync", tick, checksums: [...seen].map(([slot, checksum]) => ({ slot, checksum })), round: this.round, lasting });
      return;
    }
    if (agreed !== undefined) {
      this.hashes.delete(tick);
      this.broadcast({ t: "checked", tick }, (to) => to === slot);
      return;
    }
    const reporting = new Set([...this.sockets.values()].filter((s): s is number => s !== null && !this.isSilent(s) && !this.links.get(s)?.settling));
    if (![...reporting].every((s) => seen.has(s))) return;
    this.agreed.set(tick, String(checksum));
    for (const old of this.hashes.keys()) if (old <= tick) this.hashes.delete(old);
    // Only to those compared: one still catching up has yet to show that its world is the same.
    this.broadcast({ t: "checked", tick }, (to) => seen.has(to));
  }

  private async leave(slot: number, socket: WebSocket) {
    const meta = this.meta!;
    const seat = meta.seats.find((s) => s.slot === slot);
    this.absent.delete(slot);
    if (seat && meta.phase === "waiting" && meta.quick) {
      socket.close(1000, "left");
      this.disconnect(socket);
      return this.end(NO_SHOW);
    }
    if (seat && meta.phase === "waiting") {
      // Leaving the waiting room frees the seat for someone else.
      meta.seats = meta.seats.filter((s) => s !== seat);
      this.settleSeats();
      await this.save();
      socket.close(1000, "left");
      this.disconnect(socket);
      return;
    }
    if (seat) {
      seat.left = true;
      if (meta.phase === "running") this.went(seat, true);
    }
    await this.save();
    socket.close(1000, "left");
    this.disconnect(socket);
    // Their army fights on for whoever is still playing.
    if (seat && meta.phase === "running" && !seat.out) this.handOver(seat, true);
    if (this.meta!.seats.every((s) => s.left || s.computer)) await this.end("everyone left");
  }

  private disconnect(socket: WebSocket) {
    const slot = this.sockets.get(socket);
    if (!this.sockets.delete(socket)) return;
    const seat = slot === null || slot === undefined ? undefined : this.meta?.seats.find((s) => s.slot === slot);
    const stillHere = [...this.sockets.values()].includes(slot ?? null);
    if (seat && !seat.left && !stillHere && this.meta?.phase === "running") {
      this.absent.set(seat.slot, this.silentSince(seat.slot) ?? Date.now());
      this.went(seat);
    }
    if (this.meta && this.meta.phase !== "ended") {
      this.broadcast({ t: "players", players: this.players() });
      void this.tellLobby();
    }
    if (this.meta?.phase === "waiting") {
      this.checkCountdown();
      // A seat in the waiting room is kept a while for a reload, then freed.
      if (seat && !stillHere) {
        setTimeout(() => void this.freeSeatIfGone(seat), WAITING_SEAT_MS);
      }
    }
    if (this.sockets.size === 0) {
      this.stopClock();
      // Nobody is left to play on a match that was decided, or to be given away in it.
      this.watchers.feed();
      if (this.meta) void this.save();
      // A Quick Match yet to start has its alarm set already, for whoever does not arrive.
      if (this.meta && this.meta.phase !== "ended" && !(this.meta.quick && this.meta.phase === "waiting")) void this.ctx.storage.setAlarm(Date.now() + ABANDON_MS);
    }
  }

  private async freeSeatIfGone(seat: Seat) {
    const meta = this.meta;
    if (!meta || meta.phase !== "waiting" || !meta.seats.includes(seat) || [...this.sockets.values()].includes(seat.slot)) return;
    // Nobody else can take a seat in a Quick Match.
    if (meta.quick) return this.end(NO_SHOW);
    meta.seats = meta.seats.filter((s) => s !== seat);
    this.settleSeats();
    await this.save();
    this.broadcast({ t: "players", players: this.players() });
    await this.tellLobby();
  }

  async alarm() {
    const meta = this.meta;
    if (!meta) return;
    if (meta.phase !== "ended") {
      if (meta.quick && meta.phase === "waiting") await this.end(NO_SHOW);
      else if (this.sockets.size === 0) await this.end("abandoned");
      else await this.ctx.storage.setAlarm(Date.now() + this.kept());
    } else if (Date.now() < this.deleteAt(meta)) {
      await this.record();
      await this.ctx.storage.setAlarm(this.nextAlarm(meta));
    } else {
      await this.erase();
    }
  }

  private kept(): number {
    return Number(this.env.KEPT_MS) || KEPT_MS;
  }

  /** When a match is to be deleted, if nothing more happens in it. */
  private deleteAt(meta: Meta): number {
    return (meta.endedAt ?? meta.createdAt) + this.kept();
  }

  /** When an ended match is next to be woken. */
  private nextAlarm(meta: Meta): number {
    return meta.unrecorded ? Math.min(Date.now() + RECORD_AGAIN_MS, this.deleteAt(meta)) : this.deleteAt(meta);
  }

  /** Deletes everything stored of this match. */
  private async erase() {
    this.stopClock();
    this.meta = null;
    for (const socket of [...this.sockets.keys()]) socket.close(1000, "the match was deleted");
    this.sockets.clear();
    this.watchers.closeAll("the match was deleted");
    await this.ctx.storage.deleteAlarm();
    await this.ctx.storage.deleteAll();
  }

  /**
   * For scripts/tidy_matches.sh, which wakes the objects stored before matches were deleted: waking
   * one sets its alarm (the constructor), and one that never held a match is emptied.
   */
  async tidy(): Promise<"kept" | "emptied"> {
    if (this.meta) return "kept";
    await this.erase();
    return "emptied";
  }

  private async end(reason: string) {
    this.stopClock();
    const played = this.meta!.phase === "running";
    this.meta!.phase = "ended";
    this.meta!.endedAt ??= Date.now();
    this.meta!.reason ??= reason;
    await this.save();
    if (played) await this.checkResult(true);
    await this.ctx.storage.setAlarm(this.nextAlarm(this.meta!));
    this.broadcast({ t: "ended", reason });
    this.watchers.feed();
    await this.tellLobby();
  }

  // The result. Each game works it out for itself and says so with its pings; src/results.ts has the rules.

  /** Notes that a player has gone, unless they already had. */
  private went(seat: Seat, said = false) {
    if (said || !seat.gone) seat.gone = { at: seat.gone?.at ?? Date.now(), turn: seat.gone?.turn ?? this.meta!.nextTurn, ...(said ? { said } : {}) };
  }

  /** What a player's game says of the result, or that it plays on. */
  private hearResult(seat: Seat, ping: Extract<ClientMessage, { t: "ping" }>) {
    const meta = this.meta!;
    if (meta.result || meta.phase !== "running" || !Number.isInteger(ping.tick)) return;
    const winner = winnerOf(ping.result);
    if (winner !== undefined) {
      if (seat.claim?.winner === winner) return;
      seat.claim = { winner, tick: seat.claim?.tick ?? ping.tick! };
    } else {
      // Every game reaches the end on the same tick, so one that is past it and sees none shows
      // that one of the two is wrong, or lying.
      if (meta.contested || !meta.seats.some((each) => each !== seat && each.claim && each.claim.tick < ping.tick!)) return;
      meta.contested = true;
    }
    void this.save();
    void this.checkResult();
  }

  /** Settles the result once there is enough to go by, tells the players' accounts, and then the players. */
  private async checkResult(over = false) {
    const meta = this.meta;
    if (!meta || meta.result || (meta.phase !== "running" && !over)) return;
    // Games that part may yet be put right (`hash`), so that waits until everyone has gone.
    const doubtful = this.parted || meta.contested;
    const result: Result | null = doubtful ? (over ? { winner: null, how: "disputed" } : null) : settle(meta.seats, meta.settings.per_team, over);
    if (!result) return;
    meta.result = result;
    meta.unrecorded = meta.seats.some((seat) => seat.account);
    await this.save();
    await this.record();
  }

  private async record() {
    const meta = this.meta!;
    if (!meta.unrecorded || !meta.result) return;
    const { settings, result } = meta;
    const ended = Date.now();
    const seats = meta.seats.map((seat) => ({ slot: seat.slot, account: seat.account, faction: seat.faction ?? FACTION_IDS[0], computer: seat.computer?.level, ...(settings.strangers ? { name: seat.name } : {}) }));
    try {
      const players = this.env.PLAYERS.get(this.env.PLAYERS.idFromName("players"));
      const { changes } = await players.record({ id: meta.id, ended: meta.endedAt ?? ended, map: mapOf(settings.map), per_team: Math.max(1, settings.per_team), kind: settings.strangers ? "quick" : "friends", turns: meta.nextTurn, ...result, rateable: !!settings.strangers && settings.per_team === 1, seats });
      meta.unrecorded = false;
      meta.changes = changes;
      await this.save();
      if (changes.length > 0) this.broadcast({ t: "rated", changes });
    } catch (error) {
      // The match's alarm tries again.
      console.error("a result could not be recorded", error);
    }
  }

  // The turn clock. It runs only while someone is connected, and keeps to wall-clock time,
  // running a few turns back to back to catch up after a stall rather than drifting.

  private runClock() {
    if (this.timer || this.meta?.phase !== "running" || this.sockets.size === 0) return;
    this.decidedAt = 0;
    if (this.meta.resting) {
      this.meta.resting = false;
      void this.save();
    }
    this.due = Date.now() + TURN_MS;
    this.lastCheck = Date.now();
    this.schedule();
  }

  private stopClock() {
    if (this.timer) clearTimeout(this.timer);
    this.timer = null;
  }

  private schedule() {
    this.timer = setTimeout(() => this.tick(), Math.max(0, this.due - Date.now()));
  }

  private tick() {
    this.timer = null;
    if (this.meta?.phase !== "running" || this.sockets.size === 0) return;
    this.closeDead();
    if (this.sockets.size === 0) return;
    if (!this.decided()) this.decidedAt = 0;
    else if (Date.now() - (this.decidedAt ||= Date.now()) > (Number(this.env.RESULT_MS) || RESULT_MS)) return this.rest();
    if (this.waitForPlayers()) {
      this.timer = setTimeout(() => this.tick(), PAUSE_CHECK_MS);
      return;
    }
    const step = TURN_MS / this.speed();
    // Too far behind to catch up: start counting again from now.
    if (Date.now() - this.due > MAX_CATCH_UP * step) this.due = Date.now();
    for (let i = 0; i < MAX_CATCH_UP && this.due <= Date.now(); i++) {
      this.closeTurn();
      this.due += step;
    }
    this.schedule();
  }

  /** Whether the match is over for everyone who still commands an army in it. */
  private decided(): boolean {
    const playing = this.meta!.seats.filter((seat) => !seat.left && !seat.ai && !seat.computer);
    return playing.length > 0 && playing.every((seat) => seat.out);
  }

  /**
   * Leaves a decided match as it is, clock stopped, for as long as someone has its result on the
   * screen: a tab left open overnight would else use up the time of twenty matches. They can still
   * talk and ask for a rematch.
   */
  private rest() {
    this.meta!.resting = true;
    void this.save();
    this.watchers.feed();
  }

  /** Closes connections nothing has come from for so long that nobody can be there. */
  private closeDead() {
    for (const [socket, slot] of [...this.sockets]) {
      const link = slot === null ? undefined : this.links.get(slot);
      if (!link || Date.now() - link.heard < DEAD_MS) continue;
      try {
        socket.close(4003, "nothing heard");
      } catch {}
      this.disconnect(socket);
    }
  }

  /**
   * Holds the clock for players who dropped out, so that nobody plays on against units whose
   * owner cannot command them, and for players whose game has far to catch up: one still loading,
   * or playing the match again from its start after a reload. A drop shorter than PAUSE_GRACE_MS
   * does not hold it. Once a player has been waited for long enough the match goes on, with the AI
   * commanding their units until they have caught up again. Tells everyone when the wait starts,
   * changes and ends.
   */
  private waitForPlayers(): boolean {
    const now = Date.now();
    const passed = now - this.lastCheck;
    this.lastCheck = now;
    // With nobody there at all, there is nobody to play it for.
    if (!this.meta!.seats.some((seat) => this.isHere(seat.slot))) return true;
    const awaited: Awaited[] = [];
    for (const seat of this.meta!.seats) {
      const wait = this.awaited(seat, now);
      if (wait) awaited.push(wait);
      else this.behindSince.delete(seat.slot);
    }
    for (const wait of awaited) {
      const seat = this.meta!.seats.find((s) => s.slot === wait.slot)!;
      seat.waited = (seat.waited ?? 0) + (this.pausedFor ? passed : 0);
    }
    const told = awaited.map((wait) => `${wait.slot} ${wait.why}`).join();
    if (told !== this.pausedFor) {
      this.pausedFor = told;
      if (told) {
        const name = (slot: number) => this.meta!.seats.find((s) => s.slot === slot)?.name ?? "Player";
        this.broadcast({ t: "paused", waiting: awaited.map((wait) => ({ slot: wait.slot, name: name(wait.slot), seconds_left: wait.secondsLeft, why: wait.why })) });
        this.broadcast({ t: "players", players: this.players() });
      } else {
        // Count turns from now again, rather than racing through the ones the pause skipped.
        this.due = now;
        this.broadcast({ t: "resumed" });
      }
      this.watchers.feed();
    }
    return awaited.length > 0;
  }

  /** Whether the match waits for this player now, why, and for how much longer. */
  private awaited(seat: Seat, now: number): Awaited | null {
    const link = this.links.get(seat.slot);
    if (seat.computer || seat.left || seat.ai || seat.out) return null;
    const longest = Number(this.env.RECONNECT_WAIT_MS) || RECONNECT_WAIT_MS;
    const allowance = MAX_WAIT_MS - (seat.waited ?? 0);
    const away = this.absent.get(seat.slot) ?? this.silentSince(seat.slot);
    if (away !== undefined) {
      if (now - away < PAUSE_GRACE_MS) return null;
      const left = Math.min(away + longest - now, allowance);
      if (left > 0) return { slot: seat.slot, why: "away", secondsLeft: Math.ceil(left / 1000) };
      this.handOver(seat, true);
      return null;
    }
    if (!link || link.excused) return null;
    const holding = this.behindSince.has(seat.slot);
    const behind = this.meta!.nextTurn - link.tick;
    if (behind <= (link.settling || holding ? CAUGHT_UP : HOLD_BEHIND)) return null;
    if (!holding) this.behindSince.set(seat.slot, now);
    const left = Math.min(this.behindSince.get(seat.slot)! + longest - now, allowance);
    if (left > 0) return { slot: seat.slot, why: "behind", secondsLeft: Math.ceil(left / 1000) };
    // One who has yet to get back into the match cannot command; one who plays, slowly, can.
    if (link.settling) this.handOver(seat, true);
    else link.excused = true;
    return null;
  }

  /** The clock's speed: slower while a player's machine cannot keep up, so that they can play. */
  private speed(): number {
    let furthest = SLOW_BEHIND;
    const slow: { slot: number; name: string }[] = [];
    for (const seat of this.meta!.seats) {
      const link = this.links.get(seat.slot);
      if (!link || seat.left || seat.ai || seat.out || link.excused || link.settling || this.isSilent(seat.slot)) continue;
      const behind = this.meta!.nextTurn - link.tick;
      if (behind > SLOW_BEHIND) slow.push({ slot: seat.slot, name: seat.name });
      furthest = Math.max(furthest, behind);
    }
    const told = slow.map((s) => s.slot).join();
    if (told !== this.slowedFor) {
      this.slowedFor = told;
      this.broadcast({ t: "pace", slowed_for: slow });
    }
    return Math.max(SLOWEST, 1 - (furthest - SLOW_BEHIND) / HOLD_BEHIND);
  }

  private closeTurn() {
    const meta = this.meta!;
    const turn = meta.nextTurn++;
    const commands: TurnEntry[] = this.handovers;
    this.handovers = [];
    // Slot order, then each player's own order.
    for (const slot of [...this.pending.keys()].sort((a, b) => a - b)) {
      const queue = this.pending.get(slot)!;
      for (const command of queue.splice(0, MAX_COMMANDS_PER_TURN)) commands.push({ player: slot, command });
      if (queue.length === 0) this.pending.delete(slot);
    }
    if (commands.length > 0) this.keepTurn(turn, JSON.stringify(commands));
    this.broadcast({ t: "turn", turn, commands });
    this.watchers.turned(meta.nextTurn);
    if (turn + 1 - this.stored >= TURNS_PER_SAVE) void this.save();
  }

  /** Stores a turn's orders. When that is refused the match goes on, and remembers them instead. */
  private keepTurn(turn: number, commands: string) {
    try {
      this.ctx.storage.sql.exec("INSERT INTO turns (turn, commands) VALUES (?, ?)", turn, commands);
      this.stored = turn + 1;
    } catch (error) {
      if (this.unstored.size === 0) console.error("a turn could not be stored", error);
      this.unstored.set(turn, commands);
    }
  }

  /** The turns from `from` on, as a player who missed them is sent them. */
  private catchup(from: number): ServerMessage {
    return { t: "catchup", turns: this.log(from), next_turn: this.meta!.nextTurn, round: this.round };
  }

  /** Every turn that had commands, in order, from `from` up to `until`. */
  private log(from = 0, until = Number.MAX_SAFE_INTEGER): { turn: number; commands: TurnEntry[] }[] {
    return this.rows(from, until, -1).map((row) => ({ turn: row.turn, commands: JSON.parse(row.commands) }));
  }

  /** The same as it was stored, and at most `most` of them (-1 for all). */
  private rows(from: number, until: number, most: number): { turn: number; commands: string }[] {
    const stored = this.ctx.storage.sql.exec<{ turn: number; commands: string }>("SELECT turn, commands FROM turns WHERE turn >= ? AND turn < ? ORDER BY turn LIMIT ?", from, until, most).toArray();
    if (this.unstored.size === 0) return stored;
    const unstored = [...this.unstored].filter(([turn]) => turn >= from && turn < until).map(([turn, commands]) => ({ turn, commands }));
    const all = [...stored, ...unstored].sort((a, b) => a.turn - b.turn);
    return most < 0 ? all : all.slice(0, most);
  }

  // Watching (src/watch.ts).

  /** How many turns behind the players everyone else is kept. */
  private behind(): number {
    return Number(this.env.WATCH_BEHIND) || WATCH_BEHIND;
  }

  /** Why no more turns will come, once none will: then there is nothing left to give away. */
  private over(): string | null {
    const { phase, resting } = this.meta!;
    if (phase === "ended") return this.meta!.reason ?? "the match is over";
    return phase === "running" && (resting || (this.sockets.size === 0 && this.decided())) ? DECIDED : null;
  }

  /** The first turn that nobody but the players may have yet. */
  private shownUntil(): number {
    const { nextTurn } = this.meta!;
    return this.over() === null ? Math.max(0, nextTurn - this.behind()) : nextTurn;
  }

  private watched(): Watched {
    const { id, settings, phase, nextTurn } = this.meta!;
    return { id, settings, players: this.players(), phase: phase === "new" ? "waiting" : phase, turn: nextTurn, until: this.shownUntil(), behind: this.behind(), paused: this.pausedFor !== "" || this.sockets.size === 0, over: this.over() };
  }

  /**
   * The match as far as others may see it (`shownUntil`), as the replay file stores it (src/replay.rs), less the checksums, and less
   * what the AI ordered for a player who was gone, which only the games know.
   */
  private replay() {
    const meta = this.meta!;
    return {
      header: { seed: meta.settings.seed, map: meta.settings.map, per_team: meta.settings.per_team, starts: meta.settings.starts, fog: meta.settings.fog, version: meta.settings.version, players: meta.seats.map((s) => ({ slot: s.slot, name: s.name, faction: FACTION_IDS.indexOf(s.faction ?? FACTION_IDS[0]) })) },
      ticks: this.log(0, this.shownUntil()).map((t) => ({ tick: t.turn, commands: t.commands.filter((entry) => "command" in entry) })).filter((t) => t.commands.length > 0),
      end_tick: this.shownUntil(),
    };
  }

  private async save() {
    const { nextTurn } = this.meta!;
    // A match being played goes on without it (`keepTurn`); anything else needs it stored.
    await this.ctx.storage.put("meta", this.meta).catch((error) => {
      if (this.meta?.phase !== "running") throw error;
    });
    this.stored = Math.max(this.stored, nextTurn);
  }

  private async tellLobby() {
    const meta = this.meta!;
    const lobby = this.env.LOBBY.get(this.env.LOBBY.idFromName("lobby"));
    await lobby.update({ id: meta.id, name: meta.name, phase: meta.phase, players: meta.seats.length, capacity: this.capacity(), settings: meta.settings, created_at: meta.createdAt });
  }

  private send(socket: WebSocket, message: ServerMessage) {
    try {
      socket.send(JSON.stringify(message));
    } catch {
      this.disconnect(socket);
    }
  }

  private broadcast(message: ServerMessage, to: (slot: number) => boolean = () => true) {
    // Who has come and what they will play is no secret before the match starts.
    if (this.meta?.phase === "waiting" && ["players", "setup", "countdown"].includes(message.t)) this.watchers.broadcast(message);
    const text = JSON.stringify(message);
    for (const [socket, slot] of this.sockets) {
      if (slot === null || !to(slot)) continue;
      try {
        socket.send(text);
      } catch {
        this.disconnect(socket);
      }
    }
  }
}

/** A seat that is an AI's. Its token, which nobody is told, opens nothing. */
function computerSeat(slot: number, computer: Computer, faction?: string): Seat {
  return { slot, name: computerName(computer), token: crypto.randomUUID(), faction: faction ?? FACTION_IDS[0], left: false, computer };
}

/** What the players of a match see an AI as: "Hard AI". */
function computerName({ level }: Computer): string {
  return `${level[0].toUpperCase()}${level.slice(1)} AI`;
}

/** A short id for links: 10 characters from a 31-letter alphabet without look-alikes. */
export function matchIdFor(): string {
  const alphabet = "abcdefghjkmnpqrstuvwxyz23456789";
  const bytes = crypto.getRandomValues(new Uint8Array(10));
  return Array.from(bytes, (b) => alphabet[b % alphabet.length]).join("");
}

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } });
}
