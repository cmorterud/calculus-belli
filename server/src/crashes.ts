// Crash reports from players' browsers (assets/web/crash-reports.js sends them). One instance,
// named "crashes", which gathers the same crash into one row: what it said, where,
// how often, in which browsers, and in which build last. CI reads the list each night and opens an issue for
// new ones (scripts/report_crashes.sh).
//
// Anyone can send a report, and what one says is free text, which could name somebody. So the list
// answers only to its key (the secret CRASH_LIST_KEY, scripts/crash_list_key.sh), and to nobody where none is
// set. A report still holds nothing about the player (the browser's name and version are all that is
// kept of its user agent), and what one says is only ever shown as text. Each address may send only a few a minute, and the oldest rows make
// way for new ones, so a flood costs the list its history and nothing else.

import { DurableObject } from "cloudflare:workers";
import type { Env } from "./match";

export interface CrashReport {
  kind: "panic" | "worker" | "script";
  message: string;
  /** The calls that led to it. */
  where: string;
  /** The commit the page was built from. */
  commit: string;
  /** What draws: "webgpu", "webgl2", or "none" before anything has. */
  backend: string;
  /** How far into the match, in ticks (10 a second). */
  tick: number;
  /** The names of the options in the page's address, without their values. */
  options: string[];
  /** How long the page had been open. */
  seconds: number;
}

export interface Crash extends CrashReport {
  id: string;
  count: number;
  /** How many reports came from each browser. */
  browsers: Record<string, number>;
  first: number;
  last: number;
}

const REPORTS_PER_MINUTE = 10;
const MOST_ROWS = 500;
const MOST_BROWSERS = 30;
const KEPT_MS = 60 * 24 * 60 * 60 * 1000;
/** The longest body read: the page cuts its own to about half of this. */
export const MOST_BYTES = 8 * 1024;

const text = (value: unknown, most: number): value is string => typeof value === "string" && value.length <= most;
const count = (value: unknown): value is number => Number.isSafeInteger(value) && (value as number) >= 0;

export function validCrash(report: unknown): report is CrashReport {
  const r = report as CrashReport;
  return (
    !!r &&
    ["panic", "worker", "script"].includes(r.kind) &&
    text(r.message, 1000) &&
    r.message.length > 0 &&
    text(r.where, 2000) &&
    text(r.commit, 40) &&
    /^[0-9a-f]{7,40}$/.test(r.commit) &&
    text(r.backend, 16) &&
    count(r.tick) &&
    count(r.seconds) &&
    Array.isArray(r.options) &&
    r.options.length <= 12 &&
    r.options.every((name) => text(name, 24))
  );
}

/** "Safari 27 on macOS", from a user agent. Every browser on iOS is Safari's engine underneath. */
export function browserOf(agent: string): string {
  const systems: Array<[string, RegExp]> = [["iOS", /iPhone|iPad/], ["Android", /Android/], ["Windows", /Windows/], ["macOS", /Macintosh/], ["ChromeOS", /CrOS/], ["Linux", /Linux/]];
  const browsers: Array<[string, RegExp]> = [["Edge", /Edg(?:A|iOS)?\/(\d+)/], ["Opera", /OPR\/(\d+)/], ["Firefox", /(?:Firefox|FxiOS)\/(\d+)/], ["Chrome", /(?:Chrome|CriOS)\/(\d+)/], ["Safari", /Version\/(\d+)[\d.]* (?:Mobile\/\w+ )?Safari/]];
  const system = systems.find(([, pattern]) => pattern.test(agent))?.[0] ?? "another system";
  for (const [name, pattern] of browsers) {
    const version = pattern.exec(agent)?.[1];
    if (version) return `${name} ${version} on ${system}`;
  }
  return `another browser on ${system}`;
}

/** The same crash gets the same id: numbers in what it said vary (an index, a length), so they do
 *  not count, but the line of code after " at " does. The build does not count either. */
async function idOf(report: CrashReport): Promise<string> {
  const split = report.message.lastIndexOf(" at ");
  const said = split < 0 ? report.message : report.message.slice(0, split);
  const place = split < 0 ? "" : report.message.slice(split);
  const key = `${report.kind}\n${said.replace(/\d+/g, "#")}\n${place}`;
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(key)));
  return [...hash.slice(0, 6)].map((byte) => byte.toString(16).padStart(2, "0")).join("");
}

export class CrashLog extends DurableObject<Env> {
  private recent = new Map<string, { minute: number; count: number }>();

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    ctx.storage.sql.exec("CREATE TABLE IF NOT EXISTS crashes (id TEXT PRIMARY KEY, report TEXT NOT NULL, count INTEGER NOT NULL, browsers TEXT NOT NULL, first INTEGER NOT NULL, last INTEGER NOT NULL)");
  }

  async note(report: CrashReport, browser: string, from: string): Promise<{ id: string } | { error: string }> {
    const now = Date.now();
    const minute = Math.floor(now / 60_000);
    const seen = this.recent.get(from);
    if (seen && seen.minute === minute && seen.count >= REPORTS_PER_MINUTE) return { error: "too many reports" };
    this.recent.set(from, { minute, count: seen?.minute === minute ? seen.count + 1 : 1 });
    if (this.recent.size > 10_000) this.recent.clear();

    const id = await idOf(report);
    // Only the fields it knows, so that nothing else sent along is kept.
    const { kind, message, where, commit, backend, tick, options, seconds } = report;
    const kept = JSON.stringify({ kind, message, where, commit, backend, tick, options, seconds });
    const sql = this.ctx.storage.sql;
    const row = sql.exec<{ browsers: string }>("SELECT browsers FROM crashes WHERE id = ?", id).toArray()[0];
    const browsers: Record<string, number> = row ? JSON.parse(row.browsers) : {};
    if (browser in browsers || Object.keys(browsers).length < MOST_BROWSERS) browsers[browser] = (browsers[browser] ?? 0) + 1;
    if (row) {
      sql.exec("UPDATE crashes SET report = ?, count = count + 1, browsers = ?, last = ? WHERE id = ?", kept, JSON.stringify(browsers), now, id);
    } else {
      sql.exec("DELETE FROM crashes WHERE last < ?", now - KEPT_MS);
      sql.exec("DELETE FROM crashes WHERE id IN (SELECT id FROM crashes ORDER BY last DESC LIMIT -1 OFFSET ?)", MOST_ROWS - 1);
      sql.exec("INSERT INTO crashes (id, report, count, browsers, first, last) VALUES (?, ?, 1, ?, ?, ?)", id, kept, JSON.stringify(browsers), now, now);
    }
    return { id };
  }

  /** The crashes seen in the last `hours`, the most frequent first. */
  list(hours: number): Crash[] {
    return this.ctx.storage.sql
      .exec<{ id: string; report: string; count: number; browsers: string; first: number; last: number }>("SELECT * FROM crashes WHERE last > ? ORDER BY count DESC, last DESC LIMIT 100", Date.now() - hours * 3_600_000)
      .toArray()
      .map(({ report, browsers, ...rest }) => ({ ...(JSON.parse(report) as CrashReport), ...rest, browsers: JSON.parse(browsers) as Record<string, number> }));
  }
}

/** Whether a request brings this key, as "Authorization: Bearer <key>". The hashes are as long
 *  as each other whatever was sent, and comparing them takes as long however much of it is right. */
export async function sameKey(request: Request, key: string | undefined): Promise<boolean> {
  const given = /^Bearer (.+)$/.exec(request.headers.get("authorization") ?? "")?.[1];
  if (!key || !given) return false;
  const hash = (words: string) => crypto.subtle.digest("SHA-256", new TextEncoder().encode(words));
  return crypto.subtle.timingSafeEqual(await hash(given), await hash(key));
}

/** POST /api/crash takes a report, and GET /api/crashes?hours= lists them to whoever has the key. */
export async function crashRoute(request: Request, url: URL, env: Env, json: (body: unknown, status?: number) => Response): Promise<Response> {
  const log = env.CRASHES.get(env.CRASHES.idFromName("crashes"));
  if (url.pathname === "/api/crashes") {
    if (request.method !== "GET") return json({ error: "GET the list" }, 405);
    if (!(await sameKey(request, env.CRASH_LIST_KEY))) return json({ error: "the list needs its key" }, 401);
    const hours = Number(url.searchParams.get("hours") ?? 24);
    if (!(hours > 0 && hours <= 24 * 60)) return json({ error: "hours is from 1 to 1440" }, 400);
    return json(await log.list(hours));
  }
  if (request.method !== "POST") return json({ error: "POST a report" }, 405);
  if (Number(request.headers.get("content-length") ?? 0) > MOST_BYTES) return json({ error: "too long" }, 413);
  let report: unknown;
  try {
    report = JSON.parse((await request.text()).slice(0, MOST_BYTES));
  } catch {
    return json({ error: "send JSON" }, 400);
  }
  if (!validCrash(report)) return json({ error: "not a crash report" }, 400);
  const answer = await log.note(report, browserOf(request.headers.get("user-agent") ?? ""), request.headers.get("cf-connecting-ip") ?? "local");
  return json(answer, "error" in answer ? 429 : 200);
}
