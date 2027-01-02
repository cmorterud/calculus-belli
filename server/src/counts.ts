// Player counts: how many people arrive, start a match, get going in it, and finish it, so that the
// owner can see where they give up. assets/web/player-counts.js sends them, and /counts/
// (assets/web/counts.html) shows them. One instance, named "counts".
//
// Only sums are kept: on this day, this happened so many times. No row is about one person, no two
// can be linked to each other, and nothing a browser sends could tell people apart. An
// address (IP) is held in memory for a minute, to limit how much one can send, and never stored.
// The privacy page (assets/web/privacy.html) says all this to players: keep the two in step.
//
// Who is playing now needs no name either: an open game says so as it starts and then every five
// minutes, so as many people are playing as said so in the last five. Those are added up by the
// ten seconds and deleted after an hour; only each day's most at once stays.
//
//   POST /api/counts        { events: [{ event, mode?, nth?, detail? }, ...] }
//   GET  /api/counts?days=  the sums, and who is playing now, for whoever has the private page's key
//
//   PUT  /api/counts/me     { counted: boolean }  whether whoever sends this is counted from now on;
//                           with the key
//
// The owner can leave their own connection out. It is kept only as a hash made with the key, which says
// whether an address is that one but not what it is. What it sent before is in the sums and stays:
// nothing says which of them were its own.
//
// The key is made here the first time it is needed, so there is no secret to set. The owner reads
// the private page's link in Cloudflare's dashboard (server/README.md says where).

import { DurableObject } from "cloudflare:workers";
import { browserOf, sameKey } from "./crashes";
import { addressOf } from "./lobby";
import type { Env } from "./match";

/** What can happen, and what its detail may be. "visit" and "phone" carry the link's tag. */
const EVENTS: Record<string, RegExp> = {
  visit: /^[a-z0-9_-]{0,24}$/,
  play: /^$/,
  // Seconds from opening the page. None for an online match, which waits for
  // its players first, nor for one played again on the same page.
  drawn: /^(|0-2|3-5|6-10|11-20|21-40|41\+)$/,
  start: /^$/,
  // The first order they gave, and then how many minutes had one: a match left running has none.
  order: /^$/,
  active: /^(1|3|5|10|20|30|60)$/,
  structure: /^$/,
  unit: /^$/,
  fight: /^$/,
  minute: /^(1|2|3|5|10|15|20|30|45|60)$/,
  left: /^(0|1|2|3|5|10|15|20|30|45|60)$/,
  guide_left: /^\d{1,2}$/,
  end: /^(won|lost|draw)(:(beginner|easy|normal|hard|expert))?$/,
  shared: /^$/,
  invite: /^$/,
  invite_filled: /^$/,
  // Quick Match: someone started to search, was offered a match, and got into one.
  quick: /^(search|offer|found)$/,
  // Said every five minutes, and not kept with the rest: the game is open, and what they do in it.
  now: /^(arrived|orders|fighting|idle|watching)$/,
};
const MODES = ["", "guided", "ai", "campaign", "online", "tutorial", "scenario", "watch"];

export interface Happened {
  event: string;
  /** What was being played. */
  mode: string;
  /** Which match of the visit it was: 1, 2, or 3 for any later one. 0 outside a match. */
  nth: number;
  detail: string;
}

export interface Sum extends Happened {
  n: number;
}

export interface Playing {
  mode: string;
  doing: string;
  n: number;
}

const MOST_EVENTS = 40;
const MOST_BYTES = 8 * 1024;
const POSTS_PER_MINUTE = 30;
const MOST_LEFT_OUT = 100;
/** Links' tags counted by name in a day. Anyone can make one up, so any more are "other". */
const TAGS_PER_DAY = 60;
/** Thirteen months, so that a month can be compared with the same one a year before. */
const KEPT_DAYS = 396;
/** Sums wait in memory this long before they are written, many players' together. Well under the 10
 *  seconds after which Cloudflare may put an idle object away, and what is in its memory with it. */
const WRITE_AFTER_MS = 3_000;

/** "Now" is the last five minutes: how often an open game says so (player-counts.js). */
const NOW_MS = 5 * 60_000;
const NOW_STEP_MS = 10_000;
const NOW_KEPT_MS = 60 * 60_000;

const dayOf = (time: number) => new Date(time).toISOString().slice(0, 10);

/** What a request says happened, or null when it is not that. Only the fields it knows. */
export function readEvents(body: unknown): Happened[] | null {
  const events = (body as { events?: unknown } | null)?.events;
  if (!Array.isArray(events) || events.length === 0 || events.length > MOST_EVENTS) return null;
  const read: Happened[] = [];
  for (const each of events) {
    const { event, mode = "", nth = 0, detail = "" } = (each ?? {}) as Partial<Happened>;
    if (typeof event !== "string" || !Object.hasOwn(EVENTS, event) || typeof detail !== "string" || !EVENTS[event].test(detail)) return null;
    if (!MODES.includes(mode) || ![0, 1, 2, 3].includes(nth)) return null;
    read.push({ event, mode, nth, detail });
  }
  return read;
}

export class PlayerCounts extends DurableObject<Env> {
  /** How often each address has sent in this minute. Emptied with the minute. */
  private recent = { minute: 0, posts: new Map<string, number>() };
  private waiting = new Map<string, number>();
  /** Games that said they are open, not yet written: like `waiting`. */
  private waitingNow = new Map<string, number>();
  /** Connections not counted, as `hashOf` has them. Read once from storage. */
  private leftOut: Set<string>;
  private tags = { day: "", known: new Set<string>() };

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    ctx.storage.sql.exec("CREATE TABLE IF NOT EXISTS counts (day TEXT, event TEXT, mode TEXT, nth INTEGER, detail TEXT, n INTEGER NOT NULL, PRIMARY KEY (day, event, mode, nth, detail)) WITHOUT ROWID");
    ctx.storage.sql.exec("CREATE TABLE IF NOT EXISTS playing (at INTEGER, mode TEXT, doing TEXT, n INTEGER NOT NULL, PRIMARY KEY (at, mode, doing)) WITHOUT ROWID");
    ctx.storage.sql.exec("CREATE TABLE IF NOT EXISTS private_page (link TEXT NOT NULL)");
    ctx.storage.sql.exec("CREATE TABLE IF NOT EXISTS left_out (hash TEXT PRIMARY KEY) WITHOUT ROWID");
    this.leftOut = new Set(ctx.storage.sql.exec<{ hash: string }>("SELECT hash FROM left_out").toArray().map((row) => row.hash));
  }

  private async hashOf(from: string, origin: string): Promise<string> {
    const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(this.key(origin)), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
    const hash = await crypto.subtle.sign("HMAC", key, new TextEncoder().encode(addressOf(from)));
    return [...new Uint8Array(hash)].map((byte) => byte.toString(16).padStart(2, "0")).join("");
  }

  /** Whether this connection counts, and how many do not. */
  async counted(from: string, origin: string): Promise<{ counted: boolean; leftOut: number }> {
    return { counted: !this.leftOut.has(await this.hashOf(from, origin)), leftOut: this.leftOut.size };
  }

  /** Counts this connection from now on, or leaves it out. */
  async setCounted(from: string, origin: string, counted: boolean): Promise<{ counted: boolean; leftOut: number } | { error: string }> {
    const hash = await this.hashOf(from, origin);
    if (counted) {
      this.ctx.storage.sql.exec("DELETE FROM left_out WHERE hash = ?", hash);
      this.leftOut.delete(hash);
    } else if (!this.leftOut.has(hash)) {
      if (this.leftOut.size >= MOST_LEFT_OUT) return { error: "too many connections left out" };
      this.ctx.storage.sql.exec("INSERT INTO left_out (hash) VALUES (?)", hash);
      this.leftOut.add(hash);
    }
    return { counted, leftOut: this.leftOut.size };
  }

  /** Adds what happened to today's sums. `origin` is the site's address, for the private page's link. */
  async add(events: Happened[], from: string, origin: string): Promise<{ counted: number } | { error: string }> {
    const now = Date.now();
    const minute = Math.floor(now / 60_000);
    if (this.recent.minute !== minute) this.recent = { minute, posts: new Map() };
    const posts = this.recent.posts.get(from) ?? 0;
    if (posts >= POSTS_PER_MINUTE) return { error: "too many counts" };
    this.recent.posts.set(from, posts + 1);

    this.key(origin);
    if (this.leftOut.size > 0 && this.leftOut.has(await this.hashOf(from, origin))) return { counted: 0 };
    const day = dayOf(now);
    if (this.waiting.size + this.waitingNow.size === 0) await this.ctx.storage.setAlarm(now + WRITE_AFTER_MS);
    let open = false;
    for (const { event, mode, nth, detail } of events) {
      if (event === "now") {
        // One game says so once at a time.
        if (open) continue;
        open = true;
        const row = JSON.stringify([Math.floor(now / NOW_STEP_MS) * NOW_STEP_MS, mode, detail]);
        this.waitingNow.set(row, (this.waitingNow.get(row) ?? 0) + 1);
        continue;
      }
      const said = event === "visit" || event === "phone" ? this.tag(day, detail) : detail;
      const row = JSON.stringify([day, event, mode, nth, said]);
      this.waiting.set(row, (this.waiting.get(row) ?? 0) + 1);
    }
    return { counted: events.length };
  }

  /** A link's tag as it is counted: itself, or "other" once the day has had too many. */
  private tag(day: string, tag: string): string {
    if (this.tags.day !== day) {
      const rows = this.ctx.storage.sql.exec<{ detail: string }>("SELECT DISTINCT detail FROM counts WHERE day = ? AND event = 'visit'", day).toArray();
      this.tags = { day, known: new Set(rows.map((row) => row.detail)) };
    }
    if (tag === "" || this.tags.known.has(tag)) return tag;
    if (this.tags.known.size >= TAGS_PER_DAY) return "other";
    this.tags.known.add(tag);
    return tag;
  }

  async alarm() {
    this.write();
    // Nobody may come by again to have these deleted.
    if (this.ctx.storage.sql.exec("SELECT 1 FROM playing LIMIT 1").toArray().length > 0) await this.ctx.storage.setAlarm(Date.now() + NOW_KEPT_MS);
    this.ctx.storage.sql.exec("DELETE FROM counts WHERE day < ?", dayOf(Date.now() - KEPT_DAYS * 86_400_000));
  }

  private write() {
    for (const [row, n] of this.waiting) {
      this.ctx.storage.sql.exec("INSERT INTO counts (day, event, mode, nth, detail, n) VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT DO UPDATE SET n = n + excluded.n", ...(JSON.parse(row) as [string, string, string, number, string]), n);
    }
    this.waiting.clear();

    const now = Date.now();
    this.ctx.storage.sql.exec("DELETE FROM playing WHERE at < ?", now - NOW_KEPT_MS);
    if (this.waitingNow.size === 0) return;
    for (const [row, n] of this.waitingNow) {
      this.ctx.storage.sql.exec("INSERT INTO playing (at, mode, doing, n) VALUES (?, ?, ?, ?) ON CONFLICT DO UPDATE SET n = n + excluded.n", ...(JSON.parse(row) as [number, string, string]), n);
    }
    this.waitingNow.clear();
    // The day's most at once. No browser can send a "peak".
    const most = this.playing(now).reduce((all, each) => all + each.n, 0);
    this.ctx.storage.sql.exec("INSERT INTO counts (day, event, mode, nth, detail, n) VALUES (?, 'peak', '', 0, '', ?) ON CONFLICT DO UPDATE SET n = excluded.n WHERE excluded.n > n", dayOf(now), most);
  }

  /** How many have the game open, by what they play and do. */
  private playing(now: number): Playing[] {
    return this.ctx.storage.sql.exec("SELECT mode, doing, SUM(n) AS n FROM playing WHERE at > ? GROUP BY mode, doing ORDER BY n DESC", now - NOW_MS).toArray() as unknown as Playing[];
  }

  /** The private page's key, from its link. Deleting the link's row makes a new one. */
  key(origin: string): string {
    const sql = this.ctx.storage.sql;
    let link = sql.exec<{ link: string }>("SELECT link FROM private_page").toArray()[0]?.link;
    if (!link) {
      const key = [...crypto.getRandomValues(new Uint8Array(20))].map((byte) => byte.toString(16).padStart(2, "0")).join("");
      // The key goes with every read, so never over a plain connection.
      link = `${origin.replace(/^http:/, "https:")}/counts/#key=${key}`;
      sql.exec("INSERT INTO private_page (link) VALUES (?)", link);
    }
    return link.slice(link.indexOf("#key=") + 5);
  }

  /** Who is playing now and through the last hour (twelve times five minutes, the oldest first), the
   *  sums over the last `days`, today's included, and each day's for the main steps. */
  read(days: number): { from: string; to: string; playing: Playing[]; hour: number[]; sums: Sum[]; daily: Array<{ day: string; event: string; mode: string; n: number }> } {
    this.write();
    const now = Date.now();
    const from = dayOf(now - (days - 1) * 86_400_000);
    const sql = this.ctx.storage.sql;
    const hour = new Array<number>(NOW_KEPT_MS / NOW_MS).fill(0);
    for (const { at, n } of sql.exec<{ at: number; n: number }>("SELECT at, SUM(n) AS n FROM playing WHERE at > ? GROUP BY at", now - NOW_KEPT_MS)) hour[hour.length - 1 - Math.floor((now - at) / NOW_MS)] += n;
    return {
      from,
      to: dayOf(now),
      playing: this.playing(now),
      hour,
      sums: sql.exec("SELECT event, mode, nth, detail, SUM(n) AS n FROM counts WHERE day >= ? AND event <> 'peak' GROUP BY event, mode, nth, detail ORDER BY n DESC", from).toArray() as unknown as Sum[],
      daily: sql.exec<{ day: string; event: string; mode: string; n: number }>("SELECT day, event, mode, SUM(n) AS n FROM counts WHERE day >= ? AND (event IN ('visit', 'play', 'order', 'peak') OR (event = 'active' AND detail = '5')) GROUP BY day, event, mode ORDER BY day", from).toArray(),
    };
  }
}

/** Crawlers and link previews that run scripts are not players. */
const ROBOT = /bot\b|crawl|spider|preview|lighthouse/i;

export async function countsRoute(request: Request, url: URL, env: Env, json: (body: unknown, status?: number) => Response): Promise<Response> {
  const counts = env.COUNTS.get(env.COUNTS.idFromName("counts"));
  const from = request.headers.get("cf-connecting-ip") ?? "local";
  if (url.pathname === "/api/counts/me") {
    if (request.method !== "PUT") return json({ error: "PUT whether you are counted" }, 405);
    if (!(await sameKey(request, await counts.key(url.origin)))) return json({ error: "the counts need their key" }, 401);
    const { counted } = ((await request.json().catch(() => null)) ?? {}) as { counted?: unknown };
    if (typeof counted !== "boolean") return json({ error: "counted is true or false" }, 400);
    const answer = await counts.setCounted(from, url.origin, counted);
    return json(answer, "error" in answer ? 409 : 200);
  }
  if (request.method === "GET") {
    if (!(await sameKey(request, await counts.key(url.origin)))) return json({ error: "the counts need their key" }, 401);
    const days = Number(url.searchParams.get("days") ?? 30);
    if (!Number.isInteger(days) || days < 1 || days > KEPT_DAYS) return json({ error: `days is from 1 to ${KEPT_DAYS}` }, 400);
    return json({ ...(await counts.read(days)), you: await counts.counted(from, url.origin) });
  }
  if (request.method !== "POST") return json({ error: "POST what happened" }, 405);
  if (Number(request.headers.get("content-length") ?? 0) > MOST_BYTES) return json({ error: "too long" }, 413);
  let body: unknown;
  try {
    body = JSON.parse((await request.text()).slice(0, MOST_BYTES));
  } catch {
    return json({ error: "send JSON" }, 400);
  }
  const events = readEvents(body);
  if (!events) return json({ error: "not counts" }, 400);
  const agent = request.headers.get("user-agent") ?? "";
  if (ROBOT.test(agent)) return json({ counted: 0 });
  // What every request says of its browser anyway, cut down to "Firefox on Linux".
  const browser = browserOf(agent).replace(/ \d+ on /, " on ");
  const all = events.flatMap((each): Happened[] => {
    if (each.event === "visit" && /iPhone|iPad|Android/.test(agent)) return [each, { ...each, event: "phone" }];
    if (each.event === "play") return [each, { ...each, event: "play_browser", detail: browser }];
    if (each.event === "drawn") return [each, { ...each, event: "drawn_browser", detail: browser }];
    return [each];
  });
  const answer = await counts.add(all, from, url.origin);
  return json(answer, "error" in answer ? 429 : 200);
}
