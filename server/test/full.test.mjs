// On a day when Cloudflare's free allowance is used up, players are told so and when it is back,
// rather than that their match does not exist or the connection failed. Run with `npm test`.

import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { Relay, VERSION } from "./harness.mjs";

const relay = new Relay(undefined, 1000, [], "test/full.ts");
const FULL = /^online play is full for today, and opens again in (about \d+ hours|about an hour|\d+ minutes)\. You can still play against the AI$/;

before(() => relay.start());
after(() => relay.stop());

test("a page that asks is told when online play is back", async () => {
  const settings = { seed: 7, map: "Skirmish", per_team: 1, fog: true, version: VERSION };
  for (const [path, request] of [["matches/abcdefgh"], ["matches"], ["quick"], ["matches", { method: "POST", body: JSON.stringify({ settings }) }]]) {
    const response = await fetch(`${relay.base}/api/${path}`, request);
    assert.equal(response.status, 503, path);
    const answer = await response.json();
    assert.match(answer.error, FULL);
    assert.equal(answer.full, true);
  }
});

test("a game that joins or hosts is told on its WebSocket", async () => {
  const settings = encodeURIComponent(JSON.stringify({ seed: 7, map: "Skirmish", per_team: 1, fog: true, version: VERSION }));
  for (const path of ["matches/abcdefgh/ws", `host?settings=${settings}`]) {
    const game = relay.client(null, undefined, `ws://127.0.0.1:${relay.port}/api/${path}`);
    assert.match((await game.next((m) => m.t === "error")).message, FULL);
  }
});

test("a search for an opponent stops and says why", async () => {
  const page = relay.client(null, undefined, `ws://127.0.0.1:${relay.port}/api/quick`);
  assert.match((await page.next((m) => m.t === "stopped")).message, /^Online play is full for today/);
});
