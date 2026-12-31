// The world tally: four totals over every match anyone has played (units built, units
// destroyed, commanders fallen, strategic missiles launched). One instance, named "world".
//
// A game reports its match's running totals every 5 minutes of play and once at the end
// (src/world_tally.rs). Reports are cumulative, so a resend, a late one, or the same online match
// reported by each of its players counts once: the tally keeps what it has counted of each match
// and adds only what is new. Each increase is capped at what a match could plausibly produce in
// the time it says has passed, and each address may report only so often, so that a cheater can
// inflate a fun number by a little, never by a lot.

import { DurableObject } from "cloudflare:workers";
import type { Env } from "./match";

export const KINDS = ["built", "destroyed", "commanders", "missiles"] as const;
export type Kind = (typeof KINDS)[number];
export type Counts = Record<Kind, number>;

export interface Report {
  /** The match: "m:<id>" for an online match, "l:<random>" for a match on one machine. */
  match: string;
  /** How far into the match these totals are, in ticks (10 a second). */
  tick: number;
  totals: Counts;
}

/** The most a match can add in a minute of play (600 ticks), and to begin with. */
const PER_MINUTE: Counts = { built: 2250, destroyed: 2250, commanders: 12, missiles: 15 };
/** The most of each one match can ever add. Commanders: one for each of up to 12 players. */
const PER_MATCH: Counts = { built: 1_000_000, destroyed: 1_000_000, commanders: 12, missiles: 3000 };
/** No match is believed past six hours of play. */
const MAX_TICK = 6 * 60 * 60 * 10;
/** Reports from one address in a minute, at most. A match sends about one each 5 minutes. */
const REPORTS_PER_MINUTE = 20;
/** Matches are forgotten this long after their last report, and hourly rows after 8 days. */
const MATCH_KEPT_MS = 2 * 24 * 60 * 60 * 1000;
const HOURS_KEPT = 8 * 24;
/** Totals wait in memory this long before they are written, as the player counts do (src/counts.ts). */
const WRITE_AFTER_MS = 5_000;

export const zero = (): Counts => ({ built: 0, destroyed: 0, commanders: 0, missiles: 0 });

/** Whether a report is well formed, before any of it is believed. */
export function validReport(report: unknown): report is Report {
  const r = report as Report;
  return (
    !!r &&
    typeof r.match === "string" &&
    /^(m:[a-z0-9]{6,16}|l:[a-z0-9]{8,32})$/.test(r.match) &&
    Number.isSafeInteger(r.tick) &&
    r.tick >= 0 &&
    r.tick <= MAX_TICK &&
    !!r.totals &&
    KINDS.every((kind) => Number.isSafeInteger(r.totals[kind]) && r.totals[kind] >= 0)
  );
}

export class WorldTally extends DurableObject<Env> {
  private recent = new Map<string, { minute: number; count: number }>();
  /** What reports have added that is not yet in the tables: many players' together. */
  private waiting: Counts | null = null;

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    const sql = ctx.storage.sql;
    sql.exec("CREATE TABLE IF NOT EXISTS totals (kind TEXT PRIMARY KEY, n INTEGER NOT NULL)");
    sql.exec("CREATE TABLE IF NOT EXISTS reported (id TEXT PRIMARY KEY, tick INTEGER NOT NULL, counted TEXT NOT NULL, first INTEGER NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID");
    // Until 30 December 2026 they were in a table that took two writes for each.
    if (sql.exec("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'matches'").toArray().length > 0) {
      sql.exec("INSERT OR IGNORE INTO reported SELECT id, tick, counted, first, at FROM matches");
      sql.exec("DROP TABLE matches");
    }
    sql.exec("CREATE TABLE IF NOT EXISTS hours (hour INTEGER PRIMARY KEY, added TEXT NOT NULL)");
  }

  /** Counts what is new in a report. Returns what it added and the totals after. */
  report(report: Report, from: string): { added: Counts; totals: Counts } | { error: string } {
    const minute = Math.floor(Date.now() / 60_000);
    const seen = this.recent.get(from);
    if (seen && seen.minute === minute && seen.count >= REPORTS_PER_MINUTE) return { error: "too many reports" };
    this.recent.set(from, { minute, count: seen?.minute === minute ? seen.count + 1 : 1 });
    if (this.recent.size > 10_000) this.recent.clear();

    const sql = this.ctx.storage.sql;
    const now = Date.now();
    const row = sql.exec<{ tick: number; counted: string; first: number }>("SELECT tick, counted, first FROM reported WHERE id = ?", report.match).toArray()[0];
    const before: Counts = row ? JSON.parse(row.counted) : zero();
    const lastTick = row?.tick ?? 0;
    const first = row?.first ?? now;
    // What the play since the last report allows, plus a minute's worth to begin with; and no
    // more than has passed since the match was first heard of, plus the first report's 5 minutes,
    // so that a made-up tick cannot open the gates.
    const played = Math.max(0, report.tick - lastTick) / 600;
    const since = (now - first) / 60_000 + 6 - lastTick / 600;
    const minutes = Math.max(0, Math.min(played, since)) + 1;
    const added = zero();
    const counted = { ...before };
    for (const kind of KINDS) {
      const room = Math.max(0, PER_MATCH[kind] - before[kind]);
      added[kind] = Math.min(Math.max(0, report.totals[kind] - before[kind]), Math.floor(PER_MINUTE[kind] * minutes), room);
      counted[kind] = before[kind] + added[kind];
    }
    sql.exec("INSERT OR REPLACE INTO reported (id, tick, counted, first, at) VALUES (?, ?, ?, ?, ?)", report.match, Math.max(lastTick, report.tick), JSON.stringify(counted), first, now);
    if (KINDS.some((kind) => added[kind] > 0)) {
      if (this.waiting === null) {
        this.waiting = zero();
        void this.ctx.storage.setAlarm(now + WRITE_AFTER_MS);
      }
      for (const kind of KINDS) this.waiting[kind] += added[kind];
    }
    // Housekeeping, now and then.
    if (Math.random() < 0.02) {
      sql.exec("DELETE FROM reported WHERE at < ?", now - MATCH_KEPT_MS);
      sql.exec("DELETE FROM hours WHERE hour < ?", Math.floor(now / 3_600_000) - HOURS_KEPT);
    }
    return { added, totals: this.totals() };
  }

  alarm() {
    this.write();
  }

  /** Adds what waits to the totals and to this hour. */
  private write() {
    const added = this.waiting;
    if (added === null) return;
    this.waiting = null;
    const sql = this.ctx.storage.sql;
    for (const kind of KINDS) {
      if (added[kind] > 0) sql.exec("INSERT INTO totals (kind, n) VALUES (?, ?) ON CONFLICT(kind) DO UPDATE SET n = n + excluded.n", kind, added[kind]);
    }
    const hour = Math.floor(Date.now() / 3_600_000);
    const old = sql.exec<{ added: string }>("SELECT added FROM hours WHERE hour = ?", hour).toArray()[0];
    const inHour: Counts = old ? JSON.parse(old.added) : zero();
    for (const kind of KINDS) inHour[kind] += added[kind];
    sql.exec("INSERT OR REPLACE INTO hours (hour, added) VALUES (?, ?)", hour, JSON.stringify(inHour));
  }

  totals(): Counts {
    const totals = { ...(this.waiting ?? zero()) };
    for (const row of this.ctx.storage.sql.exec<{ kind: string; n: number }>("SELECT kind, n FROM totals")) {
      if ((KINDS as readonly string[]).includes(row.kind)) totals[row.kind as Kind] += row.n;
    }
    return totals;
  }

  /** The totals, and what was added in each of the last 24 hours (oldest first, this hour last). */
  read(): { totals: Counts; hours: Array<{ hour: number } & Counts>; at: number } {
    const now = Date.now();
    const thisHour = Math.floor(now / 3_600_000);
    const rows = new Map(
      this.ctx.storage.sql
        .exec<{ hour: number; added: string }>("SELECT hour, added FROM hours WHERE hour > ?", thisHour - 24)
        .toArray()
        .map((row) => [row.hour, JSON.parse(row.added) as Counts]),
    );
    const hours = [];
    for (let hour = thisHour - 23; hour <= thisHour; hour++) hours.push({ hour, ...(rows.get(hour) ?? zero()) });
    if (this.waiting !== null) for (const kind of KINDS) hours[hours.length - 1][kind] += this.waiting[kind];
    return { totals: this.totals(), hours, at: now };
  }
}
