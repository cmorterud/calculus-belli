// The list of matches people can join. One instance, named "lobby"; each match tells it when
// it opens, fills, starts and ends.

import { DurableObject } from "cloudflare:workers";
import type { Env } from "./match";
import type { MatchSettings } from "./protocol";

export interface Listing {
  id: string;
  name: string;
  phase: string;
  players: number;
  capacity: number;
  settings: MatchSettings;
  created_at: number;
}

/** Listings are dropped this long after a match was created, whatever state it reports. */
const STALE_MS = 6 * 60 * 60 * 1000;
/** Matches one address may open in a minute and in an hour. Matches are kept for weeks, so a
 *  script that opened them without end would fill the storage and stop online play for everyone.
 *  A rematch is not counted: its match makes it, once (src/match.ts). */
const OPENED_PER_MINUTE = 2;
const OPENED_PER_HOUR = 10;
const HOUR_MS = 60 * 60 * 1000;

/** Who counts as one address: an IPv6 network's first half, since a home has all of its second. */
export function addressOf(ip: string): string {
  if (!ip.includes(":")) return ip;
  const [head, tail] = ip.split("::");
  const before = head.split(":").filter(Boolean);
  const after = tail === undefined ? [] : tail.split(":").filter(Boolean);
  const zeros = tail === undefined ? 0 : Math.max(0, 8 - before.length - after.length);
  return [...before, ...Array<string>(zeros).fill("0"), ...after].slice(0, 4).join(":");
}

export class Lobby extends DurableObject<Env> {
  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    ctx.storage.sql.exec("CREATE TABLE IF NOT EXISTS matches (id TEXT PRIMARY KEY, created_at INTEGER NOT NULL, listing TEXT NOT NULL)");
    // When each address opened its matches of the last hour. Stored, since the lobby is out of
    // memory within minutes when nobody asks for it, and an hour's count would go with it.
    ctx.storage.sql.exec("CREATE TABLE IF NOT EXISTS opened (address TEXT NOT NULL, at INTEGER NOT NULL)");
  }

  /** Whether an address may open another match now; if so, counts it. */
  async mayOpen(ip: string): Promise<boolean> {
    const now = Date.now();
    const from = addressOf(ip);
    const sql = this.ctx.storage.sql;
    const since = (ms: number) => sql.exec<{ n: number }>("SELECT COUNT(*) AS n FROM opened WHERE address = ? AND at > ?", from, now - ms).one().n;
    const perMinute = Number(this.env.OPENED_PER_MINUTE) || OPENED_PER_MINUTE;
    const perHour = Number(this.env.OPENED_PER_HOUR) || OPENED_PER_HOUR;
    if (since(HOUR_MS) >= perHour || since(60_000) >= perMinute) return false;
    sql.exec("INSERT INTO opened (address, at) VALUES (?, ?)", from, now);
    if ((await this.ctx.storage.getAlarm()) === null) await this.ctx.storage.setAlarm(now + HOUR_MS);
    return true;
  }

  /** Forgets the addresses that opened a match an hour ago, and wakes again for the next. */
  async alarm() {
    const sql = this.ctx.storage.sql;
    sql.exec("DELETE FROM opened WHERE at <= ?", Date.now() - HOUR_MS);
    const { next } = sql.exec<{ next: number | null }>("SELECT MIN(at) AS next FROM opened").one();
    if (next !== null) await this.ctx.storage.setAlarm(next + HOUR_MS);
  }

  update(listing: Listing) {
    if (listing.phase === "ended") {
      this.ctx.storage.sql.exec("DELETE FROM matches WHERE id = ?", listing.id);
    } else {
      this.ctx.storage.sql.exec("INSERT OR REPLACE INTO matches (id, created_at, listing) VALUES (?, ?, ?)", listing.id, listing.created_at, JSON.stringify(listing));
    }
  }

  /** Matches still waiting for players, newest first. */
  list(): Listing[] {
    this.ctx.storage.sql.exec("DELETE FROM matches WHERE created_at < ?", Date.now() - STALE_MS);
    return this.ctx.storage.sql
      .exec<{ listing: string }>("SELECT listing FROM matches ORDER BY created_at DESC LIMIT 100")
      .toArray()
      .map((row) => JSON.parse(row.listing) as Listing)
      .filter((listing) => listing.phase === "waiting" && listing.players < listing.capacity);
  }
}
