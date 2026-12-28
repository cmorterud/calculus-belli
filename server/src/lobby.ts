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
/** Matches one address may open in a minute and in an hour. Every match is kept, so a script
 *  that opened them without end would fill the storage and stop online play for everyone. */
const OPENED_PER_MINUTE = 10;
const OPENED_PER_HOUR = 60;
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
  /** When each address opened its matches of the last hour. In memory only, never stored. */
  private opened = new Map<string, number[]>();

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    ctx.storage.sql.exec("CREATE TABLE IF NOT EXISTS matches (id TEXT PRIMARY KEY, created_at INTEGER NOT NULL, listing TEXT NOT NULL)");
  }

  /** Whether an address may open another match now; if so, counts it. */
  mayOpen(ip: string): boolean {
    const now = Date.now();
    const from = addressOf(ip);
    const recent = (this.opened.get(from) ?? []).filter((at) => now - at < HOUR_MS);
    const perMinute = Number(this.env.OPENED_PER_MINUTE) || OPENED_PER_MINUTE;
    if (recent.length >= OPENED_PER_HOUR || recent.filter((at) => now - at < 60_000).length >= perMinute) return false;
    recent.push(now);
    this.opened.set(from, recent);
    // Now and then, those who have opened none for an hour.
    if (this.opened.size > 1000) for (const [each, times] of this.opened) if (now - times[times.length - 1] >= HOUR_MS) this.opened.delete(each);
    return true;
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
