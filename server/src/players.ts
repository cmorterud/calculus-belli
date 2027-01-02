// The accounts of players who chose to have one: their name, rating and matches. One instance, named
// "players". src/accounts.ts signs people in and answers the site's pages; src/match.ts sends each online
// match here as it is settled (src/results.ts), which is kept only if someone in it has an account.
//
// It knows nobody's email, real name or picture: Google and Discord are not asked for them. What they
// say is an ID for the person, of which only a keyed hash is kept, which finds the account again and
// says nothing else. Names are the site's own, two words (src/names.ts), so nobody's typing is shown to others.
// Players without an account are "a guest" in other people's history, and so is one who deleted theirs.
// The privacy page (assets/web/privacy.html) says all this to players: keep the two in step.

import { DurableObject } from "cloudflare:workers";
import { after, NEW, PROVISIONAL, rate, type Rating } from "./glicko";
import { addressOf } from "./lobby";
import type { Env } from "./match";
import { anyWords, nameOf } from "./names";
import { sideOf, type How, type Winner } from "./results";

/** A player who has signed in, as a match or a search keeps them. */
export interface Account {
  id: string;
  name: string;
}

export interface MatchRecord {
  id: string;
  ended: number;
  /** What it was played on, as `mapOf` has it. */
  map: string;
  per_team: number;
  kind: "quick" | "friends";
  turns: number;
  winner: Winner | null;
  how: How;
  /** It may count for ratings, if both players have an account. */
  rateable: boolean;
  seats: { slot: number; account?: string; /** Only a name the site gave. */ name?: string; faction: string; computer?: string }[];
}

/** What a match did to a player's rating. */
export interface Change {
  slot: number;
  before: number;
  after: number;
}

export type Outcome = "won" | "lost" | "draw" | "none";

export interface PastMatch {
  id: string;
  ended: number;
  map: string;
  per_team: number;
  kind: string;
  turns: number;
  how: How;
  outcome: Outcome;
  faction: string;
  rating: { before: number; after: number } | null;
  /** Everyone else in it. `name` is null for a guest. */
  others: { name: string | null; guest: boolean; computer: string | null; faction: string; ally: boolean }[];
}

/** Won, lost and drawn. */
export interface Tally {
  won: number;
  lost: number;
  draw: number;
}

export interface Profile {
  name: string;
  since: number;
  listed: boolean;
  rating: { rating: number; deviation: number; provisional: boolean; matches: number };
  /** Against people: matches against AIs alone are in the history and not in these. */
  total: Tally;
  factions: Record<string, Tally>;
  maps: Record<string, Tally>;
}

export interface Ranked extends Tally {
  name: string;
  rating: number;
  provisional: boolean;
  matches: number;
}

/** Someone who stays signed in must come by this often. */
const SIGNED_IN_MS = 90 * 86_400_000;
/** An account nobody has used for this long is deleted. */
const UNUSED_MS = 2 * 365 * 86_400_000;
const DAY_MS = 86_400_000;
/** The same two players' matches count for ratings this often in a day, so that two friends cannot
 *  make each other's as high as they like. */
const RATED_A_DAY = 5;
/** Rated matches before a player is on the public list. */
export const LISTED_AFTER = 5;
const LISTED = 100;
export const PAGE = 30;
const SIGN_INS_PER_MINUTE = 20;
const RENAMES_PER_MINUTE = 20;

/** How a match came out for the player in seat `s` of match `m`. */
const OUTCOME = "CASE WHEN m.winner IS NULL THEN 'none' WHEN m.winner = 'draw' THEN 'draw' WHEN m.winner = (CASE WHEN s.slot < m.per_team THEN '0' ELSE '1' END) THEN 'won' ELSE 'lost' END";

interface PlayerRow extends Record<string, SqlStorageValue> {
  id: string;
  name: string;
  made: number;
  seen: number;
  listed: number;
  rating: number;
  deviation: number;
  volatility: number;
  rated_at: number | null;
  rated: number;
}

/** A map's name for the history: short, and never a player's own words, as a map they made has. */
export function mapOf(map: unknown): string {
  if (map === "Skirmish") return "skirmish";
  const { Bundled, Generated, Custom } = (map ?? {}) as { Bundled?: { name?: unknown }; Generated?: unknown; Custom?: unknown };
  if (typeof Bundled?.name === "string" && /^[a-z0-9_]{1,40}$/.test(Bundled.name)) return Bundled.name;
  return Generated ? "generated" : Custom ? "custom" : "other";
}

const hex = (bytes: ArrayBuffer | Uint8Array) => [...new Uint8Array(bytes)].map((byte) => byte.toString(16).padStart(2, "0")).join("");
const newKey = () => hex(crypto.getRandomValues(new Uint8Array(32)));
const hashOf = async (token: string) => hex(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(token)));

export class Players extends DurableObject<Env> {
  private sql: SqlStorage;
  /** How often each address or account did something in this minute. */
  private recent = { minute: 0, times: new Map<string, number>() };

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    this.sql = ctx.storage.sql;
    this.sql.exec(`
      CREATE TABLE IF NOT EXISTS keys (key TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS players (id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE, made INTEGER NOT NULL, seen INTEGER NOT NULL, listed INTEGER NOT NULL, rating REAL NOT NULL, deviation REAL NOT NULL, volatility REAL NOT NULL, rated_at INTEGER, rated INTEGER NOT NULL) WITHOUT ROWID;
      CREATE TABLE IF NOT EXISTS sign_ins (person TEXT PRIMARY KEY, provider TEXT NOT NULL, player TEXT NOT NULL) WITHOUT ROWID;
      CREATE INDEX IF NOT EXISTS sign_ins_player ON sign_ins (player);
      CREATE TABLE IF NOT EXISTS sessions (hash TEXT PRIMARY KEY, player TEXT NOT NULL, seen INTEGER NOT NULL) WITHOUT ROWID;
      CREATE INDEX IF NOT EXISTS sessions_player ON sessions (player);
      CREATE TABLE IF NOT EXISTS matches (id TEXT PRIMARY KEY, ended INTEGER NOT NULL, map TEXT NOT NULL, per_team INTEGER NOT NULL, kind TEXT NOT NULL, turns INTEGER NOT NULL, winner TEXT, how TEXT NOT NULL, rated INTEGER NOT NULL, people INTEGER NOT NULL) WITHOUT ROWID;
      CREATE TABLE IF NOT EXISTS seats (match TEXT NOT NULL, slot INTEGER NOT NULL, player TEXT, name TEXT, faction TEXT NOT NULL, computer TEXT, before REAL, after REAL, PRIMARY KEY (match, slot)) WITHOUT ROWID;
      CREATE INDEX IF NOT EXISTS seats_player ON seats (player);
    `);
  }

  /** Whether `who` may do this again in this minute; if so, counts it. */
  private may(who: string, most: number): boolean {
    const minute = Math.floor(Date.now() / 60_000);
    if (this.recent.minute !== minute) this.recent = { minute, times: new Map() };
    const times = this.recent.times.get(who) ?? 0;
    this.recent.times.set(who, times + 1);
    return times < most;
  }

  mayTry(ip: string): boolean {
    return this.may(addressOf(ip), this.env.SIGN_IN_AT ? 1000 : SIGN_INS_PER_MINUTE);
  }

  // Signing in and out.

  /** The account of whoever this is to `provider`, made if they have none, and a new session's token. */
  async signIn(provider: string, subject: string): Promise<{ token: string; made: boolean }> {
    const person = await this.personOf(provider, subject);
    const token = newKey();
    const hash = await hashOf(token);
    const now = Date.now();
    // From here on nothing waits, so two sign-ins at once cannot make two accounts.
    let player = this.sql.exec<{ player: string }>("SELECT player FROM sign_ins WHERE person = ?", person).toArray()[0]?.player;
    const made = !player;
    if (!player) {
      player = crypto.randomUUID();
      this.sql.exec("INSERT INTO players (id, name, made, seen, listed, rating, deviation, volatility, rated_at, rated) VALUES (?, ?, ?, ?, 1, ?, ?, ?, NULL, 0)", player, this.freeName(), now, now, NEW.rating, NEW.deviation, NEW.volatility);
      this.sql.exec("INSERT INTO sign_ins (person, provider, player) VALUES (?, ?, ?)", person, provider, player);
    }
    this.sql.exec("INSERT INTO sessions (hash, player, seen) VALUES (?, ?, ?)", hash, player, now);
    this.sql.exec("UPDATE players SET seen = ? WHERE id = ?", now, player);
    if ((await this.ctx.storage.getAlarm()) === null) await this.ctx.storage.setAlarm(now + DAY_MS);
    return { token, made };
  }

  /** A keyed hash of a person's ID at Google or Discord: nobody without the key can tell whose it is. */
  private async personOf(provider: string, subject: string): Promise<string> {
    let key = this.sql.exec<{ key: string }>("SELECT key FROM keys").toArray()[0]?.key;
    if (!key) this.sql.exec("INSERT INTO keys (key) VALUES (?)", (key = newKey()));
    const imported = await crypto.subtle.importKey("raw", new TextEncoder().encode(key), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
    return hex(await crypto.subtle.sign("HMAC", imported, new TextEncoder().encode(`${provider}:${subject}`)));
  }

  /** Two words that no other account has, with a number after them if need be. */
  private freeName(): string {
    for (let tries = 0; ; tries++) {
      const name = nameOf(anyWords()) + (tries < 20 ? "" : ` ${2 + Math.floor(Math.random() * 98)}`);
      if (this.sql.exec("SELECT 1 FROM players WHERE name = ?", name).toArray().length === 0) return name;
    }
  }

  /** Who a session's token is, if it is anyone's. */
  async who(token: string): Promise<Account | null> {
    const row = await this.row(token);
    return row && { id: row.id, name: row.name };
  }

  private async row(token: string): Promise<PlayerRow | null> {
    const hash = await hashOf(token);
    const now = Date.now();
    const session = this.sql.exec<{ player: string; seen: number }>("SELECT player, seen FROM sessions WHERE hash = ? AND seen > ?", hash, now - SIGNED_IN_MS).toArray()[0];
    if (!session) return null;
    // Once a day is often enough to say that they were here.
    if (now - session.seen > DAY_MS) {
      this.sql.exec("UPDATE sessions SET seen = ? WHERE hash = ?", now, hash);
      this.sql.exec("UPDATE players SET seen = ? WHERE id = ?", now, session.player);
    }
    return this.sql.exec<PlayerRow>("SELECT * FROM players WHERE id = ?", session.player).toArray()[0] ?? null;
  }

  async signOut(token: string, everywhere: boolean): Promise<void> {
    const row = await this.row(token);
    if (everywhere && row) this.sql.exec("DELETE FROM sessions WHERE player = ?", row.id);
    else this.sql.exec("DELETE FROM sessions WHERE hash = ?", await hashOf(token));
  }

  async rename(token: string): Promise<{ name: string } | { error: string } | null> {
    const row = await this.row(token);
    if (!row) return null;
    if (!this.may(row.id, RENAMES_PER_MINUTE)) return { error: "that is a lot of names: try again in a minute" };
    const name = this.freeName();
    this.sql.exec("UPDATE players SET name = ? WHERE id = ?", name, row.id);
    return { name };
  }

  async list(token: string, listed: boolean): Promise<boolean> {
    const row = await this.row(token);
    if (row) this.sql.exec("UPDATE players SET listed = ? WHERE id = ?", listed ? 1 : 0, row.id);
    return !!row;
  }

  /** Deletes the account and all that is kept of it. */
  async remove(token: string): Promise<boolean> {
    const row = await this.row(token);
    if (row) this.erase(row.id);
    return !!row;
  }

  private erase(id: string) {
    this.ctx.storage.transactionSync(() => {
      const theirs = this.sql.exec<{ match: string }>("SELECT match FROM seats WHERE player = ?", id).toArray();
      this.sql.exec("UPDATE seats SET player = NULL, name = NULL, before = NULL, after = NULL WHERE player = ?", id);
      // A match that is in nobody's history any more goes too.
      for (const { match } of theirs) {
        if (this.sql.exec("SELECT 1 FROM seats WHERE match = ? AND player IS NOT NULL LIMIT 1", match).toArray().length > 0) continue;
        this.sql.exec("DELETE FROM seats WHERE match = ?", match);
        this.sql.exec("DELETE FROM matches WHERE id = ?", match);
      }
      for (const table of ["sessions", "sign_ins"]) this.sql.exec(`DELETE FROM ${table} WHERE player = ?`, id);
      this.sql.exec("DELETE FROM players WHERE id = ?", id);
    });
  }

  /** Once a day: sessions that ran out, and accounts nobody has used for two years. */
  async alarm() {
    const now = Date.now();
    this.sql.exec("DELETE FROM sessions WHERE seen <= ?", now - SIGNED_IN_MS);
    for (const { id } of this.sql.exec<{ id: string }>("SELECT id FROM players WHERE seen <= ? LIMIT 1000", now - UNUSED_MS).toArray()) this.erase(id);
    if (this.sql.exec("SELECT 1 FROM players LIMIT 1").toArray().length > 0) await this.ctx.storage.setAlarm(now + DAY_MS);
  }

  // Matches and ratings.

  /**
   * Keeps a match, if anyone in it has an account, and rates it if it counts. Sent again, it
   * changes nothing and answers the same.
   */
  record(match: MatchRecord): { rated: boolean; changes: Change[] } {
    const before = this.sql.exec<{ rated: number }>("SELECT rated FROM matches WHERE id = ?", match.id).toArray()[0];
    if (before) {
      const changes = this.sql.exec<{ slot: number; before: number; after: number }>("SELECT slot, before, after FROM seats WHERE match = ? AND after IS NOT NULL ORDER BY slot", match.id).toArray();
      return { rated: !!before.rated, changes: changes.map((each) => ({ ...each, before: Math.round(each.before), after: Math.round(each.after) })) };
    }
    const rows = new Map<number, PlayerRow>();
    for (const seat of match.seats) {
      const row = seat.account && this.sql.exec<PlayerRow>("SELECT * FROM players WHERE id = ?", seat.account).toArray()[0];
      if (row) rows.set(seat.slot, row);
    }
    if (rows.size === 0) return { rated: false, changes: [] };
    const sides = new Set(match.seats.filter((seat) => !seat.computer).map((seat) => sideOf(seat.slot, match.per_team)));
    return this.ctx.storage.transactionSync(() => {
      const ratings = this.rateMatch(match, rows);
      this.sql.exec("INSERT INTO matches (id, ended, map, per_team, kind, turns, winner, how, rated, people) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)", match.id, match.ended, match.map, match.per_team, match.kind, match.turns, match.winner === null ? null : String(match.winner), match.how, ratings ? 1 : 0, sides.size > 1 ? 1 : 0);
      for (const seat of match.seats) {
        const row = rows.get(seat.slot);
        const now = ratings?.get(seat.slot);
        this.sql.exec("INSERT INTO seats (match, slot, player, name, faction, computer, before, after) VALUES (?, ?, ?, ?, ?, ?, ?, ?)", match.id, seat.slot, row?.id ?? null, row ? null : (seat.name ?? null), seat.faction, seat.computer ?? null, now ? row!.rating : null, now?.rating ?? null);
        if (row) this.sql.exec("UPDATE players SET seen = MAX(seen, ?) WHERE id = ?", match.ended, row.id);
        if (now) this.sql.exec("UPDATE players SET rating = ?, deviation = ?, volatility = ?, rated_at = ?, rated = rated + 1 WHERE id = ?", now.rating, now.deviation, now.volatility, match.ended, row!.id);
      }
      const changes = [...(ratings ?? [])].map(([slot, now]) => ({ slot, before: Math.round(rows.get(slot)!.rating), after: Math.round(now.rating) }));
      return { rated: !!ratings, changes };
    });
  }

  /** Both players' new ratings, or null for a match that does not count. */
  private rateMatch(match: MatchRecord, rows: Map<number, PlayerRow>): Map<number, Rating> | null {
    const [blue, red] = [rows.get(0), rows.get(1)];
    if (!match.rateable || match.winner === null || match.seats.length !== 2 || !blue || !red || blue.id === red.id) return null;
    const { n } = this.sql.exec<{ n: number }>("SELECT COUNT(*) AS n FROM seats a JOIN seats b ON b.match = a.match JOIN matches m ON m.id = a.match WHERE a.player = ? AND b.player = ? AND m.rated = 1 AND m.ended > ?", blue.id, red.id, match.ended - DAY_MS).one();
    if (n >= RATED_A_DAY) return null;
    const [one, two] = [this.ratingOf(blue, match.ended), this.ratingOf(red, match.ended)];
    const score = match.winner === "draw" ? 0.5 : match.winner === 0 ? 1 : 0;
    return new Map([
      [0, rate(one, [{ against: two, score }])],
      [1, rate(two, [{ against: one, score: 1 - score }])],
    ]);
  }

  private ratingOf(row: PlayerRow, now: number): Rating {
    return row.rated_at === null ? row : after((now - row.rated_at) / DAY_MS, row);
  }

  /** What a signed-in player's own page shows, but for their matches (`history`). */
  async profile(token: string): Promise<Profile | null> {
    const row = await this.row(token);
    if (!row) return null;
    const { rating, deviation } = this.ratingOf(row, Date.now());
    const tally = (by: string) => {
      const rows = this.sql.exec<{ what: string; outcome: Outcome; n: number }>(`SELECT ${by} AS what, ${OUTCOME} AS outcome, COUNT(*) AS n FROM seats s JOIN matches m ON m.id = s.match WHERE s.player = ? AND m.people = 1 GROUP BY 1, 2`, row.id).toArray();
      const tallies: Record<string, Tally> = {};
      for (const { what, outcome, n } of rows) if (outcome !== "none") (tallies[what] ??= { won: 0, lost: 0, draw: 0 })[outcome] += n;
      return tallies;
    };
    const factions = tally("s.faction");
    const total = { won: 0, lost: 0, draw: 0 };
    for (const each of Object.values(factions)) for (const outcome of ["won", "lost", "draw"] as const) total[outcome] += each[outcome];
    return { name: row.name, since: row.made, listed: !!row.listed, rating: { rating: Math.round(rating), deviation: Math.round(deviation), provisional: deviation > PROVISIONAL, matches: row.rated }, total, factions, maps: tally("m.map") };
  }

  /** A signed-in player's matches that ended before this moment, the latest first. */
  async history(token: string, before: number, most = PAGE): Promise<PastMatch[] | null> {
    const row = await this.row(token);
    if (!row) return null;
    interface Mine extends Record<string, SqlStorageValue> {
      id: string;
      ended: number;
      map: string;
      per_team: number;
      kind: string;
      turns: number;
      how: How;
      outcome: Outcome;
      slot: number;
      faction: string;
      before: number | null;
      after: number | null;
    }
    const mine = this.sql.exec<Mine>(`SELECT m.id, m.ended, m.map, m.per_team, m.kind, m.turns, m.how, ${OUTCOME} AS outcome, s.slot, s.faction, s.before, s.after FROM seats s JOIN matches m ON m.id = s.match WHERE s.player = ? AND m.ended < ? ORDER BY m.ended DESC LIMIT ?`, row.id, before, most).toArray();
    return mine.map(({ slot, before, after, ...match }) => {
      const others = this.sql.exec<{ slot: number; name: string | null; player: string | null; computer: string | null; faction: string }>("SELECT s.slot, COALESCE(p.name, s.name) AS name, s.player, s.computer, s.faction FROM seats s LEFT JOIN players p ON p.id = s.player WHERE s.match = ? AND s.slot <> ? ORDER BY s.slot", match.id, slot).toArray();
      return {
        ...match,
        rating: before === null || after === null ? null : { before: Math.round(before), after: Math.round(after) },
        others: others.map((each) => ({ name: each.name, guest: !each.player && !each.computer, computer: each.computer, faction: each.faction, ally: sideOf(each.slot, match.per_team) === sideOf(slot, match.per_team) })),
      };
    });
  }

  /** The public list: those who have played enough rated matches and have not asked to be left out. */
  ranked(): Ranked[] {
    const now = Date.now();
    const rows = this.sql.exec<PlayerRow>("SELECT * FROM players WHERE listed = 1 AND rated >= ? ORDER BY rating DESC, name LIMIT ?", LISTED_AFTER, LISTED).toArray();
    return rows.map((row) => {
      const tally = { won: 0, lost: 0, draw: 0 };
      for (const { outcome, n } of this.sql.exec<{ outcome: Outcome; n: number }>(`SELECT ${OUTCOME} AS outcome, COUNT(*) AS n FROM seats s JOIN matches m ON m.id = s.match WHERE s.player = ? AND m.rated = 1 GROUP BY 1`, row.id)) if (outcome !== "none") tally[outcome] = n;
      return { name: row.name, rating: Math.round(row.rating), provisional: this.ratingOf(row, now).deviation > PROVISIONAL, matches: row.rated, ...tally };
    });
  }
}
