// How long a match is kept: it deletes itself a while after it ended, whether it was played or nobody ever
// joined, also when the relay restarts in between; one being played is left alone; and asking for a
// match that does not exist stores nothing. Run with `npm test`.

import { readdirSync } from "node:fs";
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { Relay, sleep } from "./harness.mjs";

const KEPT_MS = 3000;
const KEY = "a-key-for-the-tests";
const relay = new Relay(undefined, 1000, [`KEPT_MS:${KEPT_MS}`, `CRASH_LIST_KEY:${KEY}`]);
const status = async (id, what = "") => (await fetch(`${relay.base}/api/matches/${id}${what}`)).status;
const gone = async (id, within) => {
  for (const until = Date.now() + within; Date.now() < until; await sleep(200)) if ((await status(id)) === 404) return true;
  return false;
};
/** The stored objects of the class Match: `wrangler dev` keeps a file for each, named by its id. */
const stored = () => {
  const root = new URL(`../.wrangler/test-${relay.port}/v3/do/calculus-belli-Match/`, import.meta.url);
  return readdirSync(root).filter((name) => /^[0-9a-f]{64}\.sqlite$/.test(name)).map((name) => name.slice(0, 64));
};
const tidy = (ids, key = KEY) => fetch(`${relay.base}/api/matches/tidy`, { method: "POST", headers: { authorization: `Bearer ${key}` }, body: JSON.stringify(ids) });

before(() => relay.start());
after(() => relay.stop());

async function play() {
  const { id } = await relay.createMatch();
  const players = [relay.client(id), relay.client(id)];
  for (const [index, player] of players.entries()) {
    await player.hello(["Ann", "Ben"][index]);
    await player.next((m) => m.t === "welcome");
    player.ready();
  }
  await players[0].next((m) => m.t === "start");
  return { id, players };
}

test("a match being played is left alone, and deleted a while after it ends", async () => {
  const { id, players } = await play();
  await sleep(KEPT_MS + 1500);
  assert.equal(await status(id), 200, "deleted while it was being played");
  for (const player of players) player.send({ t: "leave" });
  await sleep(1000);
  assert.equal(await status(id, "/replay"), 200, "deleted as soon as it ended");
  assert.ok(await gone(id, KEPT_MS + 3000), "still there");
  assert.equal(await status(id, "/replay"), 404);
});

test("a match nobody joins is deleted too", async () => {
  const { id } = await relay.createMatch();
  assert.ok(await gone(id, 2 * KEPT_MS + 3000), "still there");
});

test("the relay restarting does not keep a match", async () => {
  const { id, players } = await play();
  for (const player of players) player.send({ t: "leave" });
  await sleep(500);
  relay.stop();
  await sleep(1000);
  await relay.start();
  assert.ok(await gone(id, KEPT_MS + 3000), "still there");
});

test("waking stored matches needs the key, and keeps those that are one", async () => {
  const { id } = await relay.createMatch();
  assert.equal((await tidy([], "wrong")).status, 401);
  assert.equal((await tidy(["not an id"])).status, 400);
  const ids = stored();
  assert.ok(ids.length > 0);
  const answer = await (await tidy(ids.slice(-40))).json();
  assert.ok(answer.kept >= 1, JSON.stringify(answer));
  assert.equal(await status(id), 200);
});
