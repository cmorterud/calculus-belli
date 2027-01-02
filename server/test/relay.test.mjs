// Plays two fake clients through the relay under `wrangler dev`: create a match, both join, the
// match starts, orders land in turns in slot order, a checksum mismatch is reported, a player
// who drops comes back to the whole log, and the match pauses while they are away. Run with
// `npm test` (or set RELAY_PORT to use a `wrangler dev --var RECONNECT_WAIT_MS:4000` of your own).

import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { Relay, VERSION, WAIT_MS, sleep } from "./harness.mjs";

// RELAY_PORT runs against a `wrangler dev` you started yourself.
const relay = new Relay(Number(process.env.RELAY_PORT));
const { port: PORT, base: BASE } = relay;
const client = relay.client.bind(relay);
const createMatch = relay.createMatch.bind(relay);

before(() => relay.start());
after(() => relay.stop());

test("two players play through a match", async () => {
  const match = await createMatch();
  assert.equal(match.phase, "waiting");
  const listed = await (await fetch(`${BASE}/api/matches`)).json();
  assert.ok(listed.some((m) => m.id === match.id), "a new match is listed");

  const a = client(match.id);
  await a.hello("Ann");
  const welcomeA = await a.next((m) => m.t === "welcome");
  assert.equal(welcomeA.slot, 0);

  const b = client(match.id);
  await b.hello("Ben");
  const welcomeB = await b.next((m) => m.t === "welcome");
  assert.equal(welcomeB.slot, 1);

  // A full room starts only once everyone is ready, after a countdown.
  a.ready();
  await sleep(400);
  assert.ok(!a.inbox.some((m) => m.t === "start"), "started before everyone was ready");
  b.ready();
  assert.equal((await a.next((m) => m.t === "countdown")).seconds, 1);
  const startA = await a.next((m) => m.t === "start");
  await b.next((m) => m.t === "start");
  assert.equal(startA.settings.seed, 7);
  assert.equal(startA.turn_ms, 100);
  const after = await (await fetch(`${BASE}/api/matches`)).json();
  assert.ok(!after.some((m) => m.id === match.id), "a full match leaves the list");

  // Turns arrive in order, about every 100 ms.
  const first = await a.next((m) => m.t === "turn");
  assert.equal(first.turn, 0);
  const t0 = Date.now();
  await a.next((m) => m.t === "turn" && m.turn === 10);
  const elapsed = Date.now() - t0;
  assert.ok(elapsed > 700 && elapsed < 1600, `ten turns took ${elapsed} ms`);

  // Ben's order sent first still lands after Ann's in the same turn: slot order.
  b.send({ t: "orders", commands: [{ Stop: { units: [2] } }] });
  a.send({ t: "orders", commands: [{ Stop: { units: [1] } }, { Stop: { units: [3] } }] });
  const withOrders = await a.next((m) => m.t === "turn" && m.commands.length > 0);
  const sameOnB = await b.next((m) => m.t === "turn" && m.turn === withOrders.turn);
  assert.deepEqual(withOrders.commands.map((c) => c.player), [0, 0, 1]);
  assert.deepEqual(sameOnB.commands, withOrders.commands);

  // Matching checksums pass quietly; a mismatch is reported to both.
  a.send({ t: "hash", tick: 100, checksum: "123" });
  b.send({ t: "hash", tick: 100, checksum: "123" });
  a.send({ t: "hash", tick: 200, checksum: "123" });
  b.send({ t: "hash", tick: 200, checksum: "999" });
  const desync = await a.next((m) => m.t === "desync");
  assert.equal(desync.tick, 200);
  assert.ok(!a.inbox.some((m) => m.t === "desync" && m.tick === 100));

  // Ben drops and comes back with his token: same seat, and the whole log to catch up on.
  b.socket.close();
  await a.next((m) => m.t === "players" && m.players.some((p) => p.slot === 1 && !p.connected));
  const back = client(match.id, welcomeB.token);
  await back.hello("Ben");
  const rewelcome = await back.next((m) => m.t === "welcome");
  assert.equal(rewelcome.slot, 1);
  await back.next((m) => m.t === "start");
  const catchup = await back.next((m) => m.t === "catchup");
  assert.ok(catchup.turns.some((t) => t.turn === withOrders.turn), "the log holds the turn with orders");
  assert.ok(catchup.next_turn > withOrders.turn);
  const live = await back.next((m) => m.t === "turn");
  assert.ok(live.turn >= catchup.next_turn);

  // The replay holds the same orders, once they are old enough for anyone to see (WATCH_BEHIND).
  await back.next((m) => m.t === "turn" && m.turn > withOrders.turn + 6);
  const replay = await (await fetch(`${BASE}/api/matches/${match.id}/replay`)).json();
  assert.deepEqual(replay.ticks.find((t) => t.tick === withOrders.turn).commands, withOrders.commands);

  // A third player is turned away, and so is a client on another build.
  const late = client(match.id);
  await late.hello("Cat");
  assert.match((await late.next((m) => m.t === "error")).message, /full/);

  a.send({ t: "leave" });
  back.send({ t: "leave" });
  await sleep(300);
  const ended = await (await fetch(`${BASE}/api/matches/${match.id}`)).json();
  assert.equal(ended.phase, "ended");
});

test("a client on another build is refused", async () => {
  const match = await createMatch();
  const socket = new WebSocket(`ws://127.0.0.1:${PORT}/api/matches/${match.id}/ws`);
  await new Promise((resolve) => socket.addEventListener("open", resolve));
  const reply = new Promise((resolve) => socket.addEventListener("message", (e) => resolve(JSON.parse(e.data))));
  socket.send(JSON.stringify({ t: "hello", protocol: 3, version: "other-build", name: "Old" }));
  assert.match((await reply).message, /another version of the game/);
});

test("a host creates and joins a match in one WebSocket", async () => {
  const settings = { seed: 3, map: "Skirmish", per_team: 1, fog: true, version: VERSION };
  const hostUrl = `ws://127.0.0.1:${PORT}/api/host?name=Hosted&settings=${encodeURIComponent(JSON.stringify(settings))}`;
  const a = client(null, undefined, hostUrl);
  await a.hello("Ann");
  const welcome = await a.next((m) => m.t === "welcome");
  assert.equal(welcome.slot, 0);
  assert.match(welcome.match_id, /^[a-z0-9]{10}$/);
  const listed = await (await fetch(`${BASE}/api/matches`)).json();
  assert.equal(listed.find((m) => m.id === welcome.match_id)?.name, "Hosted");
  const b = client(welcome.match_id);
  await b.hello("Ben");
  a.ready();
  b.ready();
  assert.equal((await b.next((m) => m.t === "start")).settings.seed, 3);
  a.send({ t: "leave" });
  b.send({ t: "leave" });
});

/** Starts a two-player match and returns both clients once turns are flowing. */
async function startedMatch() {
  const match = await createMatch();
  const a = client(match.id);
  await a.hello("Ann");
  await a.next((m) => m.t === "welcome");
  const b = client(match.id);
  await b.hello("Ben");
  const welcomeB = await b.next((m) => m.t === "welcome");
  a.ready();
  b.ready();
  await a.next((m) => m.t === "turn");
  return { match, a, b, tokenB: welcomeB.token };
}

/** The highest turn number in a client's inbox so far. */
const lastTurn = (c) => Math.max(-1, ...c.inbox.filter((m) => m.t === "turn").map((m) => m.turn));

test("the match pauses for a player who drops, and goes on when they are back", async () => {
  const { a, b, tokenB } = await startedMatch();
  b.socket.close();
  const paused = await a.next((m) => m.t === "paused", 5000);
  assert.deepEqual(paused.waiting.map((w) => [w.slot, w.name]), [[1, "Ben"]]);
  assert.ok(paused.waiting[0].seconds_left > 0 && paused.waiting[0].seconds_left <= WAIT_MS / 1000);

  // While paused, no turns close.
  const heldAt = lastTurn(a);
  await sleep(600);
  assert.ok(lastTurn(a) <= heldAt + 1, `turns went on while paused: ${heldAt} -> ${lastTurn(a)}`);

  // Ben comes back: everyone hears the match resume, and turns flow again.
  const back = client(null, tokenB, b.socket.url);
  await back.hello("Ben");
  await back.next((m) => m.t === "catchup");
  await a.next((m) => m.t === "resumed", 3000);
  const resumedAt = lastTurn(a);
  await a.next((m) => m.t === "turn" && m.turn === resumedAt + 5, 3000);
  a.send({ t: "leave" });
  back.send({ t: "leave" });
});

test("after the wait runs out the match goes on without the missing player", async () => {
  const { a, b } = await startedMatch();
  b.socket.close();
  await a.next((m) => m.t === "paused", 5000);
  await a.next((m) => m.t === "resumed", WAIT_MS + 2000);
  const at = lastTurn(a);
  await a.next((m) => m.t === "turn" && m.turn === at + 5, 3000);
  a.send({ t: "leave" });
});

test("a blip shorter than the grace does not pause the match", async () => {
  const { a, b, tokenB } = await startedMatch();
  b.socket.close();
  const back = client(null, tokenB, b.socket.url);
  await back.hello("Ben");
  await back.next((m) => m.t === "welcome");
  await sleep(2500);
  assert.ok(!a.inbox.some((m) => m.t === "paused"), "a short drop paused the match");
  a.send({ t: "leave" });
  back.send({ t: "leave" });
});

test("a waiting room frees a seat its player leaves, and counts down only while all are ready", async () => {
  const match = await createMatch();
  const a = client(match.id);
  await a.hello("Ann");
  await a.next((m) => m.t === "welcome");
  const b = client(match.id);
  await b.hello("Ben");
  await b.next((m) => m.t === "welcome");
  a.ready();
  b.ready();
  await a.next((m) => m.t === "countdown" && m.seconds > 0);
  b.ready(false);
  assert.equal((await a.next((m) => m.t === "countdown")).seconds, null, "unready stops the countdown");
  b.send({ t: "leave" });
  const players = await a.next((m) => m.t === "players" && m.players.length === 1);
  assert.deepEqual(players.players.map((p) => p.name), ["Ann"]);
  // Someone else takes the freed seat, and the match starts with them.
  const c = client(match.id);
  await c.hello("Cat");
  assert.equal((await c.next((m) => m.t === "welcome")).slot, 1);
  c.ready();
  await c.next((m) => m.t === "start");
  a.send({ t: "leave" });
  c.send({ t: "leave" });
});

test("each player picks a faction until they are ready, and a rematch keeps it", async () => {
  const match = await createMatch();
  const a = client(match.id);
  await a.hello("Ann", undefined, "breakers");
  const welcome = await a.next((m) => m.t === "welcome");
  assert.equal(welcome.players[0].faction, "breakers");
  const b = client(match.id);
  await b.hello("Ben", undefined, "no such faction");
  assert.deepEqual((await b.next((m) => m.t === "welcome")).players.map((p) => p.faction), ["breakers", "garrison"]);
  b.send({ t: "faction", faction: "directorate" });
  await a.next((m) => m.t === "players" && m.players[1]?.faction === "directorate");
  a.ready();
  b.ready();
  await a.next((m) => m.t === "countdown" && m.seconds > 0);
  // Changing it as the match is about to start stops the count: the other must not be surprised.
  b.send({ t: "faction", faction: "garrison" });
  await a.next((m) => m.t === "countdown" && m.seconds === null);
  await a.next((m) => m.t === "players" && m.players[1]?.faction === "garrison" && !m.players[1].ready);
  b.send({ t: "faction", faction: "directorate" });
  b.ready();
  assert.deepEqual((await a.next((m) => m.t === "start")).players.map((p) => p.faction), ["breakers", "directorate"]);
  // Too late now, and a seat taken again keeps its own.
  b.send({ t: "faction", faction: "garrison" });
  const again = client(match.id, welcome.token);
  await again.hello("Ann", undefined, "garrison");
  assert.deepEqual((await again.next((m) => m.t === "start")).players.map((p) => p.faction), ["breakers", "directorate"]);
  const replay = await (await fetch(`${BASE}/api/matches/${match.id}/replay`)).json();
  assert.deepEqual(replay.header.players.map((p) => p.faction), [1, 2]);
  b.send({ t: "rematch" });
  const { match_id } = await b.next((m) => m.t === "rematch");
  const info = await (await fetch(`${BASE}/api/matches/${match_id}`)).json();
  assert.deepEqual(info.players.map((p) => [p.name, p.faction]), [["Ben", "directorate"], ["Ann", "breakers"]]);
  for (const c of [again, b]) c.send({ t: "leave" });
});

test("a rematch seats the same players on the other sides, with their tokens", async () => {
  const match = await createMatch();
  const a = client(match.id);
  await a.hello("Ann");
  const welcomeA = await a.next((m) => m.t === "welcome");
  const b = client(match.id);
  await b.hello("Ben");
  const welcomeB = await b.next((m) => m.t === "welcome");
  a.ready();
  b.ready();
  await a.next((m) => m.t === "start");
  a.send({ t: "rematch" });
  const offer = await b.next((m) => m.t === "rematch");
  assert.deepEqual(offer.asked, [0]);
  assert.notEqual(offer.match_id, match.id);
  b.send({ t: "rematch" });
  assert.deepEqual((await a.next((m) => m.t === "rematch" && m.asked.length === 2)).asked, [0, 1]);
  const info = await (await fetch(`${BASE}/api/matches/${offer.match_id}`)).json();
  assert.equal(info.settings.seed, 8, "a new seed");
  assert.deepEqual(info.players.map((p) => [p.slot, p.name]), [[0, "Ben"], [1, "Ann"]], "sides swapped");
  const listed = await (await fetch(`${BASE}/api/matches`)).json();
  assert.ok(!listed.some((m) => m.id === offer.match_id), "a rematch is not listed for strangers");
  // Each joins it with the token they already have.
  const a2 = client(offer.match_id, welcomeA.token);
  await a2.hello("Ann");
  assert.equal((await a2.next((m) => m.t === "welcome")).slot, 1);
  const b2 = client(offer.match_id, welcomeB.token);
  await b2.hello("Ben");
  assert.equal((await b2.next((m) => m.t === "welcome")).slot, 0);
  a2.ready();
  b2.ready();
  assert.equal((await a2.next((m) => m.t === "start")).settings.seed, 8);
  for (const c of [a, b, a2, b2]) c.send({ t: "leave" });
});

test("chat and pings reach the team or everyone, cleaned up and held to a limit", async () => {
  // A two-a-side match: Ann and Ben are Blue, Cat and Dan are Red.
  const match = await createMatch(2);
  const players = [];
  for (const name of ["Ann", "Ben", "Cat", "Dan"]) {
    const player = client(match.id);
    await player.hello(name);
    await player.next((m) => m.t === "welcome");
    players.push(player);
  }
  const [a, b, c, d] = players;
  for (const player of players) player.ready();
  await d.next((m) => m.t === "start");

  a.send({ t: "chat", team: true, text: "flank\nleft\u202e" });
  a.send({ t: "chat", team: false, text: "good luck" });
  assert.deepEqual(await b.next((m) => m.t === "chat"), { t: "chat", slot: 0, team: true, text: "flank left" });
  for (const player of [a, b, c, d]) assert.ok(await player.next((m) => m.t === "chat" && m.text === "good luck"));
  assert.ok(await a.next((m) => m.t === "chat" && m.team), "the sender sees their own line");
  for (const player of [c, d]) assert.ok(!player.inbox.some((m) => m.t === "chat"), "the other team saw a team line");

  d.send({ t: "mark", team: true, kind: "attack", at: [1200, -30] });
  assert.deepEqual(await c.next((m) => m.t === "mark"), { t: "mark", slot: 3, team: true, kind: "attack", at: [1200, -30] });
  // Badly formed ones and empty lines go nowhere.
  d.send({ t: "mark", team: false, kind: "dance", at: [1, 2] });
  d.send({ t: "mark", team: false, kind: "look", at: ["x", 2] });
  d.send({ t: "chat", team: false, text: "  " });
  d.send({ t: "chat", team: false, text: "é".repeat(500) });
  assert.equal((await a.next((m) => m.t === "chat")).text.length, 200);
  assert.ok(![a, b].some((player) => player.inbox.some((m) => m.t === "mark")));

  // A flood stops at the limit, for the one sending it alone.
  for (let i = 0; i < 20; i++) b.send({ t: "chat", team: false, text: `spam ${i}` });
  for (let i = 0; i < 8; i++) await a.next((m) => m.t === "chat" && m.text === `spam ${i}`);
  c.send({ t: "chat", team: false, text: "still heard" });
  await a.next((m) => m.t === "chat" && m.text === "still heard");
  await sleep(300);
  assert.ok(!a.inbox.some((m) => m.t === "chat" && m.text.startsWith("spam")), "the flood went past the limit");
  for (const player of players) player.send({ t: "leave" });
});

const report = (body) => fetch(`${BASE}/api/world/report`, { method: "POST", body: JSON.stringify(body) }).then(async (r) => ({ status: r.status, body: await r.json() }));
const counts = (built, destroyed, commanders, missiles) => ({ built, destroyed, commanders, missiles });

test("the world tally counts each match's new totals once, capped", async () => {
  const before = (await report({ match: "l:startingpoint1", tick: 0, totals: counts(0, 0, 0, 0) })).body.totals;
  const match = `l:${Math.random().toString(36).slice(2, 12)}aa`;
  const first = await report({ match, tick: 3000, totals: counts(120, 80, 0, 1) });
  assert.equal(first.status, 200);
  assert.deepEqual(first.body.added, counts(120, 80, 0, 1));
  // The same report again, as a resend or a second player of the match, adds nothing.
  const again = await report({ match, tick: 3000, totals: counts(120, 80, 0, 1) });
  assert.deepEqual(again.body.added, counts(0, 0, 0, 0));
  // The end of the match adds only what is new.
  const end = await report({ match, tick: 4200, totals: counts(150, 130, 1, 1) });
  assert.deepEqual(end.body.added, counts(30, 50, 1, 0));
  assert.equal(end.body.totals.destroyed, before.destroyed + 130);
  // A made-up tick does not open the gates: a new match adds at most about 7 minutes' worth.
  const greedy = await report({ match: `${match}b`, tick: 200_000, totals: counts(10_000_000, 0, 50, 0) });
  assert.ok(greedy.body.added.built <= 2250 * 7, `added ${greedy.body.added.built}`);
  assert.equal(greedy.body.added.commanders, 12);
  // Badly formed reports, and online matches the relay never saw, are refused.
  assert.equal((await report({ match: "x", tick: 0, totals: counts(1, 1, 1, 1) })).status, 400);
  assert.equal((await report({ match: "m:nosuchmatch", tick: 10, totals: counts(1, 0, 0, 0) })).status, 400);
  // The totals read back, with 24 hours of history ending in this one.
  const world = await (await fetch(`${BASE}/api/world`)).json();
  assert.equal(world.hours.length, 24);
  assert.ok(world.totals.built >= before.built + 150);
  assert.ok(world.hours[23].built >= 150);
});

test("the desktop game reports over a WebSocket", async () => {
  const socket = new WebSocket(`ws://127.0.0.1:${PORT}/api/world/report`);
  await new Promise((resolve, reject) => {
    socket.addEventListener("open", resolve);
    socket.addEventListener("error", reject);
  });
  const answer = new Promise((resolve) => socket.addEventListener("message", (event) => resolve(JSON.parse(event.data))));
  socket.send(JSON.stringify({ match: `l:${Math.random().toString(36).slice(2, 12)}ws`, tick: 600, totals: counts(5, 2, 0, 0) }));
  assert.deepEqual((await answer).added, counts(5, 2, 0, 0));
});
