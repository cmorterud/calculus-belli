// The relay on a day when the account has used up its free Durable Objects, for full.test.mjs: every
// one of them fails as Cloudflare makes them fail. The words are Cloudflare's.

import relay from "../src/index";
import { DurableObject } from "cloudflare:workers";

class Refused extends DurableObject {
  constructor(ctx: DurableObjectState, env: never) {
    super(ctx, env);
    throw new Error("Exceeded allowed duration in Durable Objects free tier.");
  }
}
export { Refused as Match, Refused as Lobby, Refused as WorldTally, Refused as ReplayPress, Refused as CrashLog, Refused as PlayerCounts, Refused as QuickMatch, Refused as Players };
export default relay;
