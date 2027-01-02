// Quick Match: pairs people who want an opponent now. One instance, named "quick". The page's half
// is assets/web/quick-match.js.
//
// A player's page keeps a WebSocket here while it searches. Two who wait are offered a match, and
// each has OFFER_MS to accept it, since someone may have walked off while they waited. When both
// have, their match is made with both seats taken (as a rematch is), and each page opens the game
// with its seat's token. The match itself is any other online match (src/match.ts), except that
// it ends if either player never arrives.
//
// Nothing about anyone waiting is stored: it is all kept on their WebSocket, and goes with it. The
// sockets hibernate, so an hour with one person waiting costs no more than their pings.
//
// The switch is `on` under [quick_match] in data/site.toml. While it is off the site has no
// quick-match.json (examples/site.rs), and this answers that there is no Quick Match.

import { DurableObject } from "cloudflare:workers";
import { matchIdFor, type Env } from "./match";
import { accountOf } from "./accounts";
import { addressOf } from "./lobby";
import type { Account } from "./players";
import { anyWords, nameOf, wordsOf, type Words } from "./names";
import { factionOf, type MatchSettings } from "./protocol";

/** How long two players have to accept a match. */
const OFFER_MS = 30_000;
/** Pages ping every 25 s, or once a minute in a hidden tab. One silent this long is gone. */
const SILENT_MS = 150_000;
/** The most searches at a time from one address: a household or a classroom, not a script. */
const MOST_FROM_ADDRESS = 16;
/** The most at a time from everyone. */
const MOST_WAITING = 2_000;
const MOST_BYTES = 1024;

/** What the site's quick-match.json says: the version its game is, and the maps to play. */
interface Pool {
  version: string;
  maps: unknown[];
}

/** One player waiting, as their WebSocket keeps it. */
interface Waiting {
  /** Which of the open sockets it is. */
  id: string;
  address: string;
  /** Roughly where they are, as Cloudflare names places to run a match (`placeOf`). */
  place: DurableObjectLocationHint;
  since: number;
  /** Their name (src/names.ts). None until they say they are searching. */
  words?: Words;
  /** Who they are, if they have signed in: then they go by their account's name. */
  account?: Account;
  /** The faction they will play. Their opponent is not told until both have accepted. */
  faction?: string;
  offer?: { with: string; map: unknown; until: number; accepted: boolean };
}

export type QuickClientMessage =
  /** Starts the search, or changes the faction during it. `words` is the name this page had before. */
  | { t: "search"; words?: Words; faction?: string }
  /** Asks for another name. */
  | { t: "rename" }
  | { t: "accept" }
  | { t: "decline" };

export type QuickServerMessage =
  /** This player's name, when it is given and when it changes, and its words, for the page to keep. None
   *  for an account's name, which is changed on the account's own page. */
  | { t: "name"; name: string; words?: Words }
  /** In the queue: at first, and again when an offer came to nothing through the other player. */
  | { t: "searching"; again: boolean }
  /** Someone to play. Both have to accept within `seconds`. `rated`, where both have an account: it counts for their ratings. */
  | { t: "offer"; seconds: number; map: unknown; rated?: boolean }
  /** The match, and this player's seat in it. */
  | { t: "found"; match_id: string; token: string }
  /** The search is over, and why. */
  | { t: "stopped"; why: "declined" | "missed" | "error"; message: string };

/** Where to run a match so that it is near a player, from where Cloudflare says they are. */
export function placeOf(cf: { continent?: unknown; longitude?: unknown } | undefined): DurableObjectLocationHint {
  const east = Number(cf?.longitude) || 0;
  switch (cf?.continent) {
    case "EU":
      return east > 20 ? "eeur" : "weur";
    case "AS":
      return east < 60 ? "me" : "apac";
    case "OC":
      return "oc";
    case "AF":
      return "afr";
    case "SA":
      return "sam";
    default:
      return east < -100 ? "wnam" : "enam";
  }
}

export class QuickMatch extends DurableObject<Env> {
  /** The site is published as one with this code, which starts it afresh, so once is enough. */
  private pool: Pool | null = null;

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    // Answered without waking this up.
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
  }

  async fetch(request: Request): Promise<Response> {
    const pool = await this.readPool(new URL(request.url).origin);
    if (!pool) return Response.json({ error: "there is no Quick Match" }, { status: 404 });
    if (request.headers.get("upgrade")?.toLowerCase() !== "websocket") return Response.json({ on: true });
    const address = addressOf(request.headers.get("cf-connecting-ip") ?? "local");
    if (this.ctx.getWebSockets().length >= MOST_WAITING || this.ctx.getWebSockets(address).length >= MOST_FROM_ADDRESS) return Response.json({ error: "too many searches at once" }, { status: 429 });
    const [client, server] = Object.values(new WebSocketPair());
    this.ctx.acceptWebSocket(server, [address]);
    this.keep(server, { id: crypto.randomUUID(), address, place: placeOf(request.cf as Parameters<typeof placeOf>[0]), since: Date.now(), account: accountOf(request) });
    return new Response(null, { status: 101, webSocket: client });
  }

  /** The maps and the version, or null while Quick Match is off. */
  private async readPool(origin: string): Promise<Pool | null> {
    if (this.pool) return this.pool;
    const text = this.env.QUICK_MATCH ?? (await this.env.ASSETS?.fetch(`${origin}/quick-match.json`).then((response) => (response.ok ? response.text() : null), () => null));
    try {
      const pool = JSON.parse(text ?? "null") as Pool | null;
      if (typeof pool?.version === "string" && Array.isArray(pool.maps) && pool.maps.length > 0) this.pool = pool;
    } catch {}
    return this.pool;
  }

  async webSocketMessage(socket: WebSocket, data: string | ArrayBuffer) {
    const player = this.of(socket);
    if (!player || typeof data !== "string" || data.length > MOST_BYTES) return;
    let message: QuickClientMessage;
    try {
      message = JSON.parse(data);
    } catch {
      return;
    }
    switch (message?.t) {
      case "search": {
        const first = player.words === undefined;
        const words = player.words ?? wordsOf(message.words) ?? anyWords();
        this.keep(socket, { ...player, words, faction: factionOf(message.faction) });
        if (first) {
          this.send(socket, player.account ? { t: "name", name: player.account.name } : { t: "name", name: nameOf(words), words });
          this.send(socket, { t: "searching", again: false });
          await this.pair();
        }
        return;
      }
      case "rename": {
        if (!player.words || player.account || player.offer?.accepted) return;
        const words = anyWords(player.words);
        this.keep(socket, { ...player, words });
        this.send(socket, { t: "name", name: nameOf(words), words });
        return;
      }
      case "accept":
        return this.accept(socket, player);
      case "decline":
        if (player.offer) {
          this.stop(socket, "declined", "You turned the match down.");
          await this.free(player.offer.with);
        }
    }
  }

  async webSocketClose(socket: WebSocket) {
    await this.gone(socket);
  }

  async webSocketError(socket: WebSocket) {
    await this.gone(socket);
  }

  private async gone(socket: WebSocket) {
    const offer = this.of(socket)?.offer;
    // Out of the queue at once: a closing socket can still be listed.
    socket.serializeAttachment(null);
    try {
      socket.close(1000, "gone");
    } catch {}
    if (offer) await this.free(offer.with);
  }

  /** An offer ran out: whoever had not accepted it stops searching, and the other goes on. */
  async alarm() {
    const now = Date.now();
    // Both first, since stopping one frees the other.
    const over = this.waiting().filter(([, player]) => player.offer && player.offer.until <= now);
    for (const [socket, player] of over) if (!player.offer!.accepted) this.stop(socket, "missed", "You did not accept the match in time.");
    for (const [socket, player] of over) if (player.offer!.accepted) this.searchAgain(socket);
    await this.pair();
    await this.wake();
  }

  /** Offers a match to each two who wait, the longest first, with someone near them if there is anyone. */
  private async pair() {
    // Read before looking at who waits: nothing may change between that and the offers.
    const maps = (await this.readPool("https://site"))?.maps;
    if (!maps) return;
    const now = Date.now();
    const free = this.waiting().filter(([socket, player]) => {
      if (player.words === undefined || player.offer) return false;
      const heard = this.ctx.getWebSocketAutoResponseTimestamp(socket)?.getTime() ?? player.since;
      return now - Math.max(heard, player.since) < SILENT_MS;
    });
    free.sort(([, a], [, b]) => a.since - b.since);
    while (free.length >= 2) {
      const [first, one] = free.shift()!;
      const near = free.findIndex(([, other]) => other.place === one.place);
      const [[second, two]] = free.splice(Math.max(0, near), 1);
      const offer = { map: maps[random(maps.length)], until: now + this.offerMs(), accepted: false };
      this.keep(first, { ...one, offer: { ...offer, with: two.id } });
      this.keep(second, { ...two, offer: { ...offer, with: one.id } });
      const rated = !!one.account && !!two.account && one.account.id !== two.account.id;
      for (const socket of [first, second]) this.send(socket, { t: "offer", seconds: this.offerMs() / 1000, map: offer.map, ...(rated ? { rated } : {}) });
    }
    await this.wake();
  }

  private offerMs(): number {
    return Number(this.env.OFFER_MS) || OFFER_MS;
  }

  private async accept(socket: WebSocket, player: Waiting) {
    if (!player.offer || player.offer.accepted) return;
    const accepted: Waiting = { ...player, offer: { ...player.offer, accepted: true } };
    this.keep(socket, accepted);
    const other = this.waiting().find(([, each]) => each.id === player.offer!.with);
    if (!other) return this.searchAgain(socket, true);
    if (!other[1].offer?.accepted) return;
    // Out of the queue before anything is waited for, so that neither is offered another match.
    for (const each of [socket, other[0]]) each.serializeAttachment(null);
    await this.make([[socket, accepted], other]);
  }

  /** Makes the match for two who have both accepted it, and tells each their seat. */
  private async make(players: [WebSocket, Waiting][]) {
    const pool = await this.readPool("https://site");
    const lobby = this.env.LOBBY.get(this.env.LOBBY.idFromName("lobby"));
    // Counts as a match opened by each, or by both together from the same address.
    const allowed = new Map<string, boolean>();
    for (const [, { address }] of players) if (!allowed.has(address)) allowed.set(address, await lobby.mayOpen(address));
    const may = players.map(([, { address }]) => allowed.get(address)!);
    if (!pool || may.includes(false)) {
      for (const [index, [socket, player]] of players.entries()) {
        if (!pool || !may[index]) this.stop(socket, "error", pool ? "Too many matches were started from your address. Try again in a while." : "Quick Match is closed for now.");
        else this.searchAgain(socket, false, player);
      }
      return this.pair();
    }
    // Either may be Blue.
    if (random(2)) players.reverse();
    const id = matchIdFor();
    const settings: MatchSettings = { seed: random(2 ** 31), map: players[0][1].offer!.map, per_team: 1, fog: true, version: pool.version, strangers: true };
    const names = players.map(([, player]) => player.account?.name ?? nameOf(player.words!));
    // Two of the same name could not tell each other apart. An account keeps its own.
    if (names[0] === names[1]) {
      const which = players[1][1].account ? 0 : 1;
      names[which] = nameOf(anyWords(players[which][1].words));
    }
    const seats = players.map(([, player], slot) => ({ slot, name: names[slot], token: crypto.randomUUID(), faction: player.faction, left: false, account: player.account?.id }));
    const match = this.env.MATCH.get(this.env.MATCH.idFromName(id), { locationHint: players[random(2)][1].place });
    const made = await match.fetch(new Request("https://match/init", { method: "POST", body: JSON.stringify({ id, name: "Quick Match", settings, seats, quick: true }) })).then((response) => response.ok, () => false);
    for (const [slot, [socket]] of players.entries()) {
      if (!made) {
        this.stop(socket, "error", "The match could not be made. Search again.");
        continue;
      }
      this.send(socket, { t: "found", match_id: id, token: seats[slot].token });
      this.close(socket, "found");
    }
  }

  /** The player with this id has lost the one they were offered. */
  private async free(id: string) {
    const other = this.waiting().find(([, each]) => each.id === id);
    if (other) this.searchAgain(other[0]);
    await this.pair();
  }

  /** Back to the queue, in the same place as before. */
  private searchAgain(socket: WebSocket, pair = false, player = this.of(socket)) {
    if (!player) return;
    this.keep(socket, { ...player, offer: undefined });
    this.send(socket, { t: "searching", again: true });
    if (pair) return this.pair();
  }

  private stop(socket: WebSocket, why: "declined" | "missed" | "error", message: string) {
    socket.serializeAttachment(null);
    this.send(socket, { t: "stopped", why, message });
    this.close(socket, why);
  }

  /** Wakes this when the next offer runs out, and not at all without one. */
  private async wake() {
    const next = Math.min(...this.waiting().map(([, player]) => player.offer?.until ?? Infinity));
    if (next < Infinity) await this.ctx.storage.setAlarm(next);
    else await this.ctx.storage.deleteAlarm();
  }

  private waiting(): [WebSocket, Waiting][] {
    return this.ctx.getWebSockets().flatMap((socket) => {
      const player = this.of(socket);
      return player ? [[socket, player] as [WebSocket, Waiting]] : [];
    });
  }

  private of(socket: WebSocket): Waiting | null {
    return socket.deserializeAttachment() as Waiting | null;
  }

  private keep(socket: WebSocket, player: Waiting) {
    socket.serializeAttachment(player);
  }

  private send(socket: WebSocket, message: QuickServerMessage) {
    try {
      socket.send(JSON.stringify(message));
    } catch {}
  }

  private close(socket: WebSocket, why: string) {
    try {
      socket.close(1000, why);
    } catch {}
  }
}

/** A whole number under `below`, for a map, a seed or a side: nothing secret. */
function random(below: number): number {
  return Math.floor(Math.random() * below);
}
