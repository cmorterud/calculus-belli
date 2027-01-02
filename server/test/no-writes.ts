// The relay on a day when the account may write no more rows, for idle.test.mjs: a match under way
// cannot store its turns. The words are Cloudflare's. A match here can also be made to fall over.

import relay from "../src/index";
import { Match as Real } from "../src/match";
import type { Env } from "../src/match";
export { Lobby, WorldTally, ReplayPress, CrashLog, PlayerCounts, QuickMatch, Players } from "../src/index";

export class Match extends Real {
  constructor(ctx: DurableObjectState, env: Env) {
    const { sql } = ctx.storage;
    const exec = sql.exec.bind(sql);
    Object.defineProperty(sql, "exec", {
      value: (query: string, ...values: unknown[]) => {
        if (query.startsWith("INSERT INTO turns")) throw new Error("Exceeded allowed rows written in Durable Objects free tier.");
        return exec(query, ...values);
      },
    });
    super(ctx, env);
  }

  /** Falls over when a player says so, as an object can at any time. */
  async webSocketMessage(socket: WebSocket, data: string | ArrayBuffer) {
    if (data === '{"t":"fall over"}') this.ctx.abort("fell over");
    await super.webSocketMessage(socket, data);
  }
}
export default relay;
