// The relay with a meter on it, for test/crowd.mjs: how many requests, WebSocket messages and rows
// written the crowd costs, by Durable Object class. Cloudflare's free plan allows so many of each a
// day (README.md, "How many players it can take"). GET /meter reads it. Never deployed.

import relay from "../src/index";
import * as real from "../src/index";

const used: Record<string, number> = {};
const count = (what: string, n = 1) => (used[what] = (used[what] ?? 0) + n);

/** Every row written, as Cloudflare counts them: SQL, stored values and alarms alike. */
function meter(ctx: DurableObjectState, name: string) {
  const { storage } = ctx;
  const { sql } = storage;
  const exec = sql.exec.bind(sql);
  const wrap = (on: object, method: string, value: unknown) => Object.defineProperty(on, method, { value, configurable: true });
  wrap(sql, "exec", (query: string, ...values: unknown[]) => {
    const cursor = exec(query, ...values);
    if (/^\s*(INSERT|UPDATE|DELETE|CREATE)/i.test(query)) count(`${name} rows`, cursor.rowsWritten);
    return cursor;
  });
  const put = storage.put.bind(storage) as (...given: unknown[]) => Promise<void>;
  const setAlarm = storage.setAlarm.bind(storage);
  wrap(storage, "put", (...given: unknown[]) => (count(`${name} rows`), put(...given)));
  wrap(storage, "setAlarm", (at: number) => (count(`${name} rows`), setAlarm(at)));
}

type Class = new (ctx: DurableObjectState, env: never) => object;
function metered<T extends Class>(Real: T, name: string): T {
  const Metered = class extends (Real as Class) {
    constructor(ctx: DurableObjectState, env: never) {
      count(`${name} starts`);
      meter(ctx, name);
      super(ctx, env);
    }
  };
  // Calls from elsewhere, and messages to the sockets Cloudflare holds: 20 of those are billed as one.
  for (const method of Object.getOwnPropertyNames(Real.prototype)) {
    const own = Real.prototype[method as keyof object] as unknown;
    if (method === "webSocketMessage" || method === "fetch" || method === "alarm") {
      Object.defineProperty(Metered.prototype, method, {
        value(this: object, ...given: unknown[]) {
          count(`${name} ${method === "webSocketMessage" ? "messages" : "requests"}`);
          return (own as (...given: unknown[]) => unknown).apply(this, given);
        },
      });
    }
  }
  return Metered as unknown as T;
}

export const Match = metered(real.Match as unknown as Class, "Match");
export const Lobby = metered(real.Lobby as unknown as Class, "Lobby");
export const WorldTally = metered(real.WorldTally as unknown as Class, "WorldTally");
export const ReplayPress = metered(real.ReplayPress as unknown as Class, "ReplayPress");
export const CrashLog = metered(real.CrashLog as unknown as Class, "CrashLog");
export const PlayerCounts = metered(real.PlayerCounts as unknown as Class, "PlayerCounts");
export const QuickMatch = metered(real.QuickMatch as unknown as Class, "QuickMatch");
export const Players = metered(real.Players as unknown as Class, "Players");

export default {
  async fetch(request: Request, env: never, ctx: ExecutionContext): Promise<Response> {
    if (new URL(request.url).pathname === "/api/meter") return Response.json(used);
    count("Worker requests");
    return relay.fetch(request, env, ctx);
  },
};
