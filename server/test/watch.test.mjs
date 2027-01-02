// Watching a match as it is played, under `wrangler dev`: watchers are sent the same turns as the
// players, a while later and never sooner, and take no seat and no part. Run with `npm test`.

import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { Relay, sleep } from "./harness.mjs";

/** How many turns behind watchers are here, instead of 1,800: 2 seconds. */
const BEHIND = 20;
const relay = new Relay(undefined, 1000, [`WATCH_BEHIND:${BEHIND}`, "RESULT_MS:1000"]);

before(() => relay.start());
after(() => relay.stop());

const info = async (id) => (await fetch(`${relay.base}/api/matches/${id}`)).json();
const stop = (unit) => ({ Stop: { units: [unit] } });

/** Two players in a match that has started. */
async function playing() {
  const { id } = await relay.createMatch();
  const [a, b] = [relay.client(id), relay.client(id)];
  await a.hello("Ann", 0);
  await a.next((m) => m.t === "welcome");
  await b.hello("Ben", 0);
  await b.next((m) => m.t === "welcome");
  a.ready();
  b.ready();
  await Promise.all([a, b].map((player) => player.next((m) => m.t === "start")));
  return { id, a, b, going: keepPlaying([a, b]) };
}

/** Pings for the players, as their games do, so that the match does not wait for them. */
function keepPlaying(players) {
  const last = players.map(() => 0);
  players.forEach((player, at) => player.socket.addEventListener("message", ({ data }) => {
    const message = JSON.parse(data);
    if (message.t === "turn") last[at] = message.turn + 1;
  }));
  const say = (out = false) => players.forEach((player, at) => player.socket.readyState === 1 && player.send({ t: "ping", id: 1, tick: last[at], out }));
  const timer = setInterval(say, 500);
  return { last, out: () => { clearInterval(timer); say(true); return setInterval(() => say(true), 500); }, stop: () => clearInterval(timer) };
}

/** The turns with orders in what a watcher was sent, and how far that goes. */
function seenBy(watcher) {
  const batches = watcher.inbox.filter((m) => m.t === "catchup");
  return { turns: batches.flatMap((m) => m.turns), until: batches.at(-1)?.next_turn ?? 0 };
}

test("a watcher is sent every turn, some time after the players and never sooner", async () => {
  const { id, a, b, going } = await playing();
  const watcher = relay.watcher(id);
  // Nothing may reach a watcher before the players are this far past it.
  let early = null;
  watcher.socket.addEventListener("message", ({ data }) => {
    const message = JSON.parse(data);
    const furthest = Math.max(...going.last);
    if (message.t === "catchup" && message.next_turn > furthest - BEHIND + 3) early = `${message.next_turn} while the players were at ${furthest}`;
  });
  await watcher.hello("Wim", 0);
  const welcome = await watcher.next((m) => m.t === "welcome");
  assert.deepEqual([welcome.slot, welcome.token], [255, ""], "a watcher has nobody's seat");
  await watcher.next((m) => m.t === "start");
  assert.deepEqual(await a.next((m) => m.t === "watchers"), { t: "watchers", count: 1 }, "the players are told");

  a.send({ t: "orders", commands: [stop(1)] });
  b.send({ t: "orders", commands: [stop(2)] });
  const given = await a.next((m) => m.t === "turn" && m.commands.length > 0);
  a.send({ t: "hash", tick: 100, checksum: "77" });
  b.send({ t: "hash", tick: 100, checksum: "77" });
  const live = await watcher.next((m) => m.t === "live");
  assert.equal(live.behind, BEHIND);
  const shown = await watcher.next((m) => m.t === "catchup" && m.turns.length > 0, 8000);
  assert.deepEqual(shown.turns[0], { turn: given.turn, commands: given.commands });
  const sums = await watcher.next((m) => m.t === "sums", 15_000);
  assert.deepEqual(sums.sums, [[100, "77"]], "and what the world should be by then");
  assert.equal(early, null, `a watcher was sent turn ${early}`);

  // The replay route gives no more away than a watcher sees.
  const replay = await (await fetch(`${relay.base}/api/matches/${id}/replay`)).json();
  assert.ok(replay.end_tick <= Math.max(...going.last) - BEHIND + 3, `the replay ends at ${replay.end_tick}, the players are at ${going.last}`);

  // One who comes later is sent it from the start, and one who comes back, from where they were.
  const late = relay.watcher(id);
  await late.hello("Liv", 0);
  const all = await late.next((m) => m.t === "catchup");
  assert.deepEqual(all.turns.map((t) => t.turn), [...new Set([given.turn, ...all.turns.map((t) => t.turn)])]);
  const back = relay.watcher(id);
  await back.hello("Wim", given.turn + 1);
  assert.ok((await back.next((m) => m.t === "catchup")).turns.every((t) => t.turn > given.turn));
  assert.equal((await a.next((m) => m.t === "watchers" && m.count === 3)).count, 3);
  back.socket.close();
  assert.equal((await a.next((m) => m.t === "watchers" && m.count === 2)).count, 2);
  going.stop();
});

test("a watcher has no part in the match", async () => {
  const { id, a, going } = await playing();
  const watcher = relay.watcher(id);
  await watcher.hello("Wim", 0);
  await watcher.next((m) => m.t === "start");
  for (const message of [{ t: "orders", commands: [stop(9)] }, { t: "chat", team: false, text: "look behind you" }, { t: "mark", team: false, kind: "look", at: [1, 2] }, { t: "hash", tick: 100, checksum: "1" }, { t: "rematch" }, { t: "leave" }, { t: "log", from: 0 }]) watcher.send(message);
  await sleep(1000);
  assert.ok(!a.inbox.some((m) => ["chat", "mark", "desync", "rematch", "error"].includes(m.t) || (m.t === "turn" && m.commands.length > 0)), "the players heard of it");
  const { players, capacity, watchers } = await info(id);
  assert.deepEqual([players.length, capacity, watchers], [2, 2, 1]);
  // Nor is it told what it should not know yet: here, that Ann has gone.
  a.socket.close();
  const other = relay.watcher(id);
  await other.hello("Liv", 0);
  await sleep(300);
  assert.ok((await other.next((m) => m.t === "start")).players.every((p) => p.connected && !p.left && !p.ai));
  assert.ok(!watcher.inbox.some((m) => m.t === "players" || m.t === "paused"));
  // But that no more of it comes for now.
  await watcher.next((m) => m.t === "live" && m.paused, 8000);
  going.stop();
});

test("a watcher there before the match waits for it to start", async () => {
  const { id } = await relay.createMatch();
  const watcher = relay.watcher(id);
  await watcher.hello("Wim", 0);
  assert.equal((await watcher.next((m) => m.t === "welcome")).players.length, 0);
  // Answered by Cloudflare, without waking the match.
  watcher.socket.send('{"t":"ping","id":4294967295}');
  await watcher.next((m) => m.t === "pong" && m.id === 4294967295);
  const [a, b] = [relay.client(id), relay.client(id)];
  await a.hello("Ann", 0);
  await watcher.next((m) => m.t === "players" && m.players.length === 1);
  await b.hello("Ben", 0);
  await watcher.next((m) => m.t === "players" && m.players.length === 2);
  a.ready();
  b.ready();
  await watcher.next((m) => m.t === "start");
  const going = keepPlaying([a, b]);
  assert.ok((await watcher.next((m) => m.t === "catchup", 8000)).next_turn > 0);
  going.stop();
});

test("once the match is over a watcher is sent the rest and let go", async () => {
  const { id, a, going } = await playing();
  const watcher = relay.watcher(id);
  let closed = null;
  watcher.socket.addEventListener("close", ({ code }) => (closed = code));
  await watcher.hello("Wim", 0);
  await sleep(3000);
  assert.equal(closed, null);
  // Somebody has won, and a second later (RESULT_MS) the clock stops, with both still there.
  const timer = going.out();
  const ended = await watcher.next((m) => m.t === "ended", 8000);
  clearInterval(timer);
  assert.match(ended.reason, /decided/);
  assert.equal(seenBy(watcher).until, (await info(id)).turn, "up to the very last turn");
  await sleep(200);
  assert.equal(closed, 1000);
  assert.ok(a.inbox.some((m) => m.t === "watchers" && m.count === 0));
  // Its page says so too, though the players could still come back to it.
  assert.equal((await info(id)).phase, "running");
  assert.match(await (await fetch(`${relay.base}/w/${id}`)).text(), /The match is over/);

  // It can still be watched from the start: by its replay as well.
  const later = relay.watcher(id);
  await later.hello("Liv", 0);
  await later.next((m) => m.t === "ended");
  assert.equal(seenBy(later).until, (await info(id)).turn);
  assert.equal((await (await fetch(`${relay.base}/api/matches/${id}/replay`)).json()).end_tick, (await info(id)).turn);
});

test("players who all leave end it for the watchers as well", async () => {
  const { id, a, b, going } = await playing();
  const watcher = relay.watcher(id);
  await watcher.hello("Wim", 0);
  await sleep(500);
  a.send({ t: "leave" });
  b.send({ t: "leave" });
  assert.equal((await watcher.next((m) => m.t === "ended")).reason, "everyone left");
  assert.equal(seenBy(watcher).until, (await info(id)).turn);
  going.stop();
});

test("a relay that restarts sends a watcher on from where they were", async () => {
  const { id, a, b, going } = await playing();
  const watcher = relay.watcher(id);
  await watcher.hello("Wim", 0);
  await watcher.next((m) => m.t === "catchup", 8000);
  const before = seenBy(watcher).until || 10;
  going.stop();
  relay.stop("SIGKILL");
  await sleep(500);
  await relay.start();
  const back = relay.watcher(id);
  await back.hello("Wim", before);
  await back.next((m) => m.t === "start");
  await back.next((m) => m.t === "live" && m.paused);
  assert.ok((await info(id)).turn >= Math.max(...going.last), "no turn's number is used twice");
  for (const each of [a, b]) each.socket.close();
});

test("another version is turned away, and so is a match there is none of", async () => {
  const { id, going } = await playing();
  const watcher = relay.watcher(id);
  await watcher.hello("Wim", 0, undefined, "an older one");
  assert.match((await watcher.next((m) => m.t === "error")).message, /another version/);
  assert.equal((await fetch(`${relay.base}/api/matches/nosuchmatch/watch`)).status, 404);
  going.stop();
});

test("a watch link's page says who plays and opens the match", async () => {
  const { id } = await relay.createMatch();
  const page = async () => (await fetch(`${relay.base}/w/${id}`)).text();
  assert.match(await page(), /has not started yet/);
  const [a, b] = [relay.client(id), relay.client(id)];
  await a.hello("Ann <b>", 0, "breakers");
  await b.hello("Ben", 0);
  await b.next((m) => m.t === "welcome");
  a.ready();
  b.ready();
  await a.next((m) => m.t === "start");
  await a.next((m) => m.t === "turn");
  const html = await page();
  assert.match(html, /<meta property="og:title" content="Watch live: Ann &lt;b&gt; vs Ben, Skirmish 1v1">/);
  assert.match(html, /being played now/);
  assert.match(html, /Breakers&#39; Union/);
  assert.ok(html.includes(`href="/?spectate=${id}"`), "Watch opens it in the game");
  a.send({ t: "leave" });
  b.send({ t: "leave" });
  await sleep(300);
  assert.match(await page(), /still watch it from the start/);
  assert.equal((await fetch(`${relay.base}/w/nosuchmatch`)).status, 404);
  assert.equal((await fetch(`${relay.base}/w/${id}/more`)).status, 404);
});
