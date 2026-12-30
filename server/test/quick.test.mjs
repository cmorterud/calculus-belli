// Quick Match (src/quick.ts): two people who search are offered a match, and get it once both accept.
// Run with `npm test`.

import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { Relay, VERSION, sleep } from "./harness.mjs";

const MAPS = ["Skirmish", { Bundled: { name: "whetstone" } }];
const ARRIVE_MS = 3000;
const relay = new Relay(undefined, 1000, [`QUICK_MATCH:${JSON.stringify({ version: VERSION, maps: MAPS })}`, `ARRIVE_MS:${ARRIVE_MS}`]);
const off = new Relay();
// The site's own limits on matches opened, and offers that soon run out.
const limited = new Relay(undefined, null, ["OFFER_MS:2000", `QUICK_MATCH:${JSON.stringify({ version: VERSION, maps: MAPS })}`]);

before(() => Promise.all([relay.start(), off.start(), limited.start()]));
after(() => [relay, off, limited].forEach((each) => each.stop()));

const kind = (t) => (m) => m.t === t;

/** Someone who searches, and is in the queue. */
async function search(words, on = relay) {
  const player = on.client(null, undefined, `ws://127.0.0.1:${on.port}/api/quick`);
  await new Promise((resolve, reject) => {
    player.socket.addEventListener("open", resolve);
    player.socket.addEventListener("error", reject);
  });
  player.send({ t: "search", words });
  player.called = (await player.next(kind("name"))).name;
  assert.deepEqual(await player.next(kind("searching")), { t: "searching", again: false });
  return player;
}

/** Two players taken as far as their seats in a match. */
async function matched(on = relay) {
  const players = [await search(undefined, on), await search(undefined, on)];
  for (const player of players) await player.next(kind("offer"));
  for (const player of players) player.send({ t: "accept" });
  return Promise.all(players.map((player) => player.next(kind("found"))));
}

test("two who search play each other once both accept", async () => {
  const ann = await search();
  const ben = await search();
  const offers = [await ann.next(kind("offer")), await ben.next(kind("offer"))];
  assert.deepEqual(offers[0], offers[1]);
  assert.equal(offers[0].seconds, 30);
  assert.ok(MAPS.some((map) => JSON.stringify(map) === JSON.stringify(offers[0].map)));
  ann.send({ t: "accept" });
  await assert.rejects(ann.next(kind("found"), 500), "not before the other accepts");
  ben.send({ t: "accept" });
  const seats = [await ann.next(kind("found")), await ben.next(kind("found"))];
  assert.equal(seats[0].match_id, seats[1].match_id);
  assert.notEqual(seats[0].token, seats[1].token);

  const info = await (await fetch(`${relay.base}/api/matches/${seats[0].match_id}`)).json();
  assert.deepEqual([info.phase, info.capacity, info.settings.version, info.settings.fog], ["waiting", 2, VERSION, true]);
  assert.deepEqual(info.settings.map, offers[0].map);
  assert.deepEqual(info.players.map((p) => p.name).sort(), [ann.called, ben.called].sort());
  assert.equal(info.settings.strangers, true);
  assert.ok(!JSON.stringify(info).includes(seats[0].token), "a seat's token is its player's alone");

  // Each game takes its seat; nobody else can, and the list of open matches leaves it out.
  const stranger = relay.client(seats[0].match_id);
  await stranger.hello("Eve");
  assert.match((await stranger.next(kind("error"))).message, /full/);
  const games = seats.map((seat) => relay.client(seat.match_id, seat.token));
  for (const game of games) await game.hello("ignored", 0);
  const slots = await Promise.all(games.map(async (game) => (await game.next(kind("welcome"))).slot));
  assert.deepEqual([...slots].sort(), [0, 1]);
  assert.ok(!(await (await fetch(`${relay.base}/api/matches`)).json()).some((match) => match.id === seats[0].match_id));
  for (const game of games) game.ready();
  await Promise.all(games.map((game) => game.next(kind("start"))));
  // It goes on past the time they had to arrive.
  await sleep(ARRIVE_MS + 500);
  assert.equal((await (await fetch(`${relay.base}/api/matches/${seats[0].match_id}`)).json()).phase, "running");
  for (const game of games) game.send({ t: "leave" });
});

test("each plays the faction they had picked last, which the other learns only with the match", async () => {
  const ann = await search();
  ann.send({ t: "search", faction: "breakers" });
  ann.send({ t: "search", faction: "garrison" });
  const ben = await search();
  for (const player of [ann, ben]) assert.deepEqual(Object.keys(await player.next(kind("offer"))).sort(), ["map", "seconds", "t"]);
  // Ann still may change hers until she accepts.
  ann.send({ t: "search", faction: "directorate" });
  for (const player of [ann, ben]) player.send({ t: "accept" });
  const { match_id } = await ann.next(kind("found"));
  const info = await (await fetch(`${relay.base}/api/matches/${match_id}`)).json();
  assert.deepEqual(Object.fromEntries(info.players.map((p) => [p.name, p.faction])), { [ann.called]: "directorate", [ben.called]: "garrison" });
});

test("names are the server's own: kept, changed for another, never typed, and never both the same", async () => {
  const ann = await search([0, 0]);
  assert.equal(ann.called, "Amber Anchor");
  ann.send({ t: "rename" });
  const { name, words } = await ann.next(kind("name"));
  assert.notEqual(name, ann.called);
  assert.match(name, /^[A-Z][a-z]+ [A-Z][a-z]+$/);
  const ben = await search(words);
  assert.equal(ben.called, name, "the name a page kept");
  for (const player of [ann, ben]) await player.next(kind("offer"));
  for (const player of [ann, ben]) player.send({ t: "accept" });
  const seats = await Promise.all([ann, ben].map((player) => player.next(kind("found"))));
  const names = async (id) => (await (await fetch(`${relay.base}/api/matches/${id}`)).json()).players.map((p) => p.name);
  const both = await names(seats[0].match_id);
  assert.ok(both.includes(name) && both[0] !== both[1], `${both}`);

  // What a game says it is called does not change it, in the match or its rematch.
  const games = seats.map((seat) => relay.client(seat.match_id, seat.token));
  for (const game of games) await game.hello("rude words", 0);
  for (const game of games) game.ready();
  await games[0].next(kind("start"));
  games[0].send({ t: "rematch" });
  const { match_id } = await games[0].next(kind("rematch"));
  assert.deepEqual((await names(match_id)).sort(), both.sort());
  const again = relay.client(match_id, seats[0].token);
  await again.hello("rude words");
  assert.equal((await again.next(kind("welcome"))).settings.strangers, true);
  again.send({ t: "leave" });
  await again.next(kind("players")).catch(() => {});
  const other = relay.client(match_id);
  await other.hello("rude words");
  assert.ok(!(await other.next(kind("welcome"))).players.some((p) => p.name.includes("rude")));
  for (const game of [...games, other]) game.send({ t: "leave" });

  for (const nonsense of ["rude words", ["rude", "words"], [0], [-1, 0], [0, 9999], [0.5, 0], ["0", "0"], [null, "length"]]) {
    const player = await search(nonsense);
    assert.match(player.called, /^[A-Z][a-z]+ [A-Z][a-z]+$/, JSON.stringify(nonsense));
    player.socket.close();
    await sleep(50);
  }
});

test("when one declines or goes, the other searches on and meets the next", async () => {
  const ann = await search();
  const ben = await search();
  await ann.next(kind("offer"));
  await ben.next(kind("offer"));
  ann.send({ t: "accept" });
  ben.send({ t: "decline" });
  assert.equal((await ben.next(kind("stopped"))).why, "declined");
  assert.deepEqual(await ann.next(kind("searching")), { t: "searching", again: true });

  const cam = await search();
  await ann.next(kind("offer"));
  await cam.next(kind("offer"));
  cam.socket.close();
  await ann.next(kind("searching"));

  // Someone who stopped searching is offered to nobody.
  const dee = await search();
  await ann.next(kind("offer"));
  await dee.next(kind("offer"));
  dee.send({ t: "accept" });
  await assert.rejects(ann.next(kind("found"), 500), "Ann's earlier yes was to another match");
  ann.send({ t: "accept" });
  assert.equal((await ann.next(kind("found"))).match_id, (await dee.next(kind("found"))).match_id);
});

test("whoever lets an offer run out stops searching, and the other goes on", async () => {
  const ann = await search(undefined, limited);
  const ben = await search(undefined, limited);
  await ann.next(kind("offer"));
  await ben.next(kind("offer"));
  ann.send({ t: "accept" });
  assert.equal((await ben.next(kind("stopped"))).why, "missed");
  await ann.next(kind("searching"));
  ann.socket.close();
});

test("a match ends when one of its two never arrives, or leaves before it starts", async () => {
  const [ann] = await matched();
  const game = relay.client(ann.match_id, ann.token);
  await game.hello("Ann", 0);
  game.ready();
  assert.match((await game.next(kind("ended"), ARRIVE_MS + 3000)).reason, /did not arrive/);

  const seats = await matched();
  const games = seats.map((seat) => relay.client(seat.match_id, seat.token));
  for (const each of games) await each.hello("x", 0);
  for (const each of games) await each.next(kind("welcome"));
  games[0].send({ t: "leave" });
  assert.match((await games[1].next(kind("ended"))).reason, /did not arrive/);
});

test("a ping is answered, and nonsense is not", async () => {
  const ann = await search();
  const pong = new Promise((resolve) => ann.socket.addEventListener("message", (event) => resolve(event.data), { once: true }));
  for (const nonsense of ["", "null", "7", '{"t":"accept"}', "x".repeat(5000)]) ann.socket.send(nonsense);
  ann.socket.send("ping");
  assert.equal(await pong, "pong");
  ann.socket.close();
});

test("matches made count towards what an address may open", async () => {
  // Both from this address, so each match counts once.
  await matched(limited);
  await matched(limited);
  const players = [await search(undefined, limited), await search(undefined, limited)];
  for (const player of players) await player.next(kind("offer"));
  for (const player of players) player.send({ t: "accept" });
  for (const player of players) assert.match((await player.next(kind("stopped"))).message, /Too many matches/);
});

test("without the site's quick-match.json there is no Quick Match", async () => {
  assert.equal((await fetch(`${off.base}/api/quick`)).status, 404);
  assert.equal((await fetch(`${relay.base}/api/quick`)).status, 200);
  const socket = new WebSocket(`ws://127.0.0.1:${off.port}/api/quick`);
  assert.equal(await new Promise((resolve) => ["open", "error"].forEach((name) => socket.addEventListener(name, () => resolve(name)))), "error");
});
