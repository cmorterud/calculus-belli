// The lobby, before a match starts: the host changes the map and the seats, gives some to AIs,
// players move between them, and nobody stays ready through a change. Run with `npm test`.

import { describe, test, before, after } from "node:test";
import assert from "node:assert/strict";
import { Relay, VERSION, sleep } from "./harness.mjs";

const relay = new Relay();
before(() => relay.start());
after(() => relay.stop());

const HARD = { level: "hard", strategy: "rush" };

async function open(per_team = 1, more = { lobby: true }) {
  const response = await fetch(`${relay.base}/api/matches`, { method: "POST", body: JSON.stringify({ name: "test", settings: { seed: 7, map: "Skirmish", per_team, fog: true, version: VERSION, ...more } }) });
  assert.equal(response.status, 200);
  return (await response.json()).id;
}

/** A game in the lobby, which knows its own seat as the relay tells it. */
async function join(id, name, token) {
  const link = relay.client(id, token);
  link.socket.addEventListener("message", (event) => {
    const m = JSON.parse(event.data);
    if (m.t === "setup" || m.t === "players") link.last = m.t;
    if (m.t === "welcome" || m.t === "seated") link.slot = m.slot;
    if (m.t === "welcome") link.token = m.token;
    if (m.players) link.players = m.players;
    if (m.settings) link.settings = m.settings;
  });
  await new Promise((resolve) => link.socket.addEventListener("open", resolve));
  link.send({ t: "hello", protocol: 3, version: VERSION, name, token, lobby: true });
  await link.next((m) => m.t === "welcome");
  return link;
}

/** Sends a message and waits until its effect has come back. */
async function change(link, message) {
  link.inbox.length = 0;
  link.send(message);
  await link.next((m) => m.t === "setup");
  // The one after it: one from before may have come in just now.
  while (link.last !== "players") await sleep(5);
}

/** Who sits where: a name for each seat, or "-". */
const seats = (link) => Array.from({ length: link.settings.per_team * 2 }, (_, slot) => link.players.find((p) => p.slot === slot)?.name ?? "-");
const close = (...links) => links.forEach((link) => link.socket.close());

describe("the lobby", { concurrency: true }, () => {
  test("the host says which start each seat has", async () => {
    const id = await open(2, { lobby: true, map: { Bundled: { name: "stillwater" } }, starts: [1, 6, 5, 2] });
    const ann = await join(id, "Ann");
    assert.deepEqual(ann.settings.starts, [1, 6, 5, 2]);
    await change(ann, { t: "setup", starts: [3, 6, 5, 2] });
    assert.deepEqual(ann.settings.starts, [3, 6, 5, 2]);
    // What cannot be leaves them as they were.
    for (const starts of [[1, 1, 2, 3], [1, 2], [0, 1, 2, 3], ["1", 2, 3, 4], "1,2,3,4"]) await change(ann, { t: "setup", starts });
    assert.deepEqual(ann.settings.starts, [3, 6, 5, 2]);
    // A start is the seat's, so whoever moves there has it.
    await change(ann, { t: "move", slot: 3 });
    assert.deepEqual(ann.settings.starts, [3, 6, 5, 2]);
    // Another size or map has starts of its own, unless they come with it.
    await change(ann, { t: "setup", per_team: 1 });
    assert.equal(ann.settings.starts, undefined);
    await change(ann, { t: "setup", map: { Bundled: { name: "highland" } }, starts: [4, 1] });
    assert.deepEqual(ann.settings.starts, [4, 1]);
    await change(ann, { t: "setup", map: "Skirmish" });
    assert.equal(ann.settings.starts, undefined);
    await change(ann, { t: "setup", starts: [2, 1] });
    await change(ann, { t: "setup", starts: null });
    assert.equal(ann.settings.starts, undefined);
    close(ann);
  });

  test("two friends play a co-op match against two AIs", async () => {
    const id = await open();
    const ann = await join(id, "Ann");
    await change(ann, { t: "setup", per_team: 2, map: { Bundled: { name: "stillwater" } }, fog: false, seats: [{ slot: 1, computer: null }, { slot: 2, computer: HARD, faction: "breakers" }] });
    assert.deepEqual(ann.settings.map, { Bundled: { name: "stillwater" } });
    assert.equal(ann.settings.fog, false);
    const ben = await join(id, "Ben");
    assert.equal(ben.slot, 1);
    assert.deepEqual(seats(ben), ["Ann", "Ben", "Hard AI", "Easy AI"]);
    assert.deepEqual(ben.players.map((p) => !!p.host), [true, false, false, false]);
    assert.deepEqual(ben.players[2].computer, HARD);
    assert.equal(ben.players[2].faction, "breakers");
    ann.ready();
    ben.ready();
    const start = await ben.next((m) => m.t === "start");
    assert.equal(start.players.length, 4);
    await ben.next((m) => m.t === "turn" && m.turn === 5);
    assert.ok(!ben.inbox.some((m) => m.t === "paused"), "the match waits for nobody in an AI's seat");
    // The rematch keeps the AIs, on the other side.
    ann.send({ t: "rematch" });
    const { match_id } = await ann.next((m) => m.t === "rematch");
    const again = await join(match_id, "Ann", ann.token);
    assert.equal(again.slot, 2);
    assert.deepEqual(again.players.map((p) => [p.slot, p.name, !!p.host]), [[0, "Hard AI", false], [1, "Easy AI", false], [2, "Ann", true], [3, "Ben", false]]);
    // With both people gone there is nobody to play it for.
    ann.send({ t: "leave" });
    await ben.next((m) => m.t === "players" && m.players[0].left);
    ben.send({ t: "leave" });
    for (let i = 0; i < 40 && (await (await fetch(`${relay.base}/api/matches/${id}`)).json()).phase !== "ended"; i++) await sleep(50);
    assert.equal((await (await fetch(`${relay.base}/api/matches/${id}`)).json()).phase, "ended");
    close(again);
  });

  test("a change by the host makes nobody ready, and stops the countdown", async () => {
    const id = await open();
    const ann = await join(id, "Ann");
    const ben = await join(id, "Ben");
    ann.ready();
    ben.ready();
    await ben.next((m) => m.t === "countdown" && m.seconds);
    ann.send({ t: "setup", fog: false });
    await ben.next((m) => m.t === "countdown" && m.seconds === null);
    await ben.next((m) => m.t === "players" && m.players.every((p) => !p.ready));
    await sleep(500);
    assert.ok(!ben.inbox.some((m) => m.t === "start"));
    close(ann, ben);
  });

  test("players move to free seats and AIs', and the host may move too", async () => {
    const id = await open();
    const ann = await join(id, "Ann");
    await change(ann, { t: "setup", per_team: 2, seats: [{ slot: 1, computer: HARD }, { slot: 2, computer: null }] });
    const ben = await join(id, "Ben");
    assert.equal(ben.slot, 2);
    await change(ben, { t: "move", slot: 1 });
    assert.equal(ben.slot, 1);
    assert.deepEqual(seats(ben), ["Ann", "Ben", "Hard AI", "Easy AI"]);
    // Another player's seat cannot be taken.
    ben.send({ t: "move", slot: 0 });
    await change(ann, { t: "move", slot: 3 });
    assert.equal(ann.slot, 3);
    assert.deepEqual(seats(ann), ["Easy AI", "Ben", "Hard AI", "Ann"]);
    // Each still speaks for themselves.
    ben.ready();
    await ann.next((m) => m.t === "players" && m.players.find((p) => p.name === "Ben").ready && !m.players.find((p) => p.name === "Ann").ready);
    close(ann, ben);
  });

  test("fewer seats keep every player, and there cannot be fewer than players", async () => {
    const id = await open();
    const ann = await join(id, "Ann");
    await change(ann, { t: "setup", per_team: 4, seats: [{ slot: 1, computer: null }, { slot: 3, computer: null }] });
    assert.deepEqual(seats(ann), ["Ann", "-", "Easy AI", "-", "-", "Easy AI", "Easy AI", "Easy AI"]);
    const ben = await join(id, "Ben");
    const cat = await join(id, "Cat");
    assert.deepEqual([ben.slot, cat.slot], [1, 3]);
    await change(ann, { t: "setup", per_team: 2 });
    assert.deepEqual([ann.slot, ben.slot, cat.slot], [0, 1, 2]);
    await change(ann, { t: "setup", per_team: 1 });
    assert.equal(ann.settings.per_team, 2, "three players do not fit in a 1v1");
    close(ann, ben, cat);
  });

  test("a match grows to a 6v6, every seat of which can be set, and no other size past a 4v4", async () => {
    const id = await open();
    const ann = await join(id, "Ann");
    await change(ann, { t: "setup", per_team: 6, seats: Array.from({ length: 11 }, (_, at) => ({ slot: at + 1, computer: at === 10 ? null : HARD })) });
    assert.deepEqual(seats(ann), ["Ann", ...Array(10).fill("Hard AI"), "-"]);
    const ben = await join(id, "Ben");
    assert.equal(ben.slot, 11);
    await change(ann, { t: "setup", per_team: 5 });
    assert.equal(ann.settings.per_team, 6);
    close(ann, ben);
  });

  test("only the host changes the match, and the next player is host once they go", async () => {
    const id = await open();
    const ann = await join(id, "Ann");
    const ben = await join(id, "Ben");
    ben.send({ t: "setup", fog: false });
    await change(ann, { t: "setup", seed: 9 });
    assert.deepEqual([ann.settings.fog, ann.settings.seed], [true, 9]);
    ann.send({ t: "leave" });
    await ben.next((m) => m.t === "players" && m.players.length === 1 && m.players[0].host);
    await change(ben, { t: "setup", fog: false, seats: [{ slot: 0, computer: HARD }] });
    assert.deepEqual(seats(ben), ["Hard AI", "Ben"]);
    close(ben);
  });

  test("the host turns a player out by giving their seat away, but not themselves", async () => {
    const id = await open();
    const ann = await join(id, "Ann");
    const ben = await join(id, "Ben");
    await change(ann, { t: "setup", seats: [{ slot: 1, computer: HARD }, { slot: 0, computer: HARD }] });
    assert.match((await ben.next((m) => m.t === "error")).message, /gave your seat/);
    assert.deepEqual(seats(ann), ["Ann", "Hard AI"]);
    close(ann);
  });

  test("what cannot be is left as it was", async () => {
    const id = await open();
    const ann = await join(id, "Ann");
    for (const nonsense of [{ per_team: 9 }, { per_team: "2" }, { fog: "no" }, { seed: -1 }, { map: { Custom: { toml: "x".repeat(20_000) } } }, { seats: "all" }, { seats: [null, {}, { slot: 7, computer: HARD }, { slot: 1, computer: { level: "fierce", strategy: "rush" } }, { slot: 1, faction: "breakers" }] }]) {
      await change(ann, { t: "setup", ...nonsense });
      assert.deepEqual([ann.settings.per_team, ann.settings.fog, ann.settings.seed, ann.settings.map, seats(ann)], [1, true, 7, "Skirmish", ["Ann", "-"]], JSON.stringify(nonsense).slice(0, 80));
    }
    close(ann);
  });

  test("a match that is not from the lobby cannot be changed, and a lobby takes only games that play its AIs", async () => {
    const plain = await join(await open(1, {}), "Ann");
    plain.send({ t: "setup", fog: false });
    plain.send({ t: "move", slot: 1 });
    plain.ready();
    await plain.next((m) => m.t === "players" && m.players[0].ready);
    assert.ok(!plain.inbox.some((m) => m.t === "setup" || m.t === "seated"));
    const old = relay.client(await open());
    await old.hello("Old");
    assert.match((await old.next((m) => m.t === "error")).message, /another version/);
    close(plain, old);
  });

  test("a lobby is as it was after its match was put away, whoever moved in it", async () => {
    const id = await open(2);
    const ann = await join(id, "Ann");
    await change(ann, { t: "setup", seats: [{ slot: 1, computer: HARD }, { slot: 3, computer: HARD }, { slot: 2, computer: null }] });
    const ben = await join(id, "Ben");
    await change(ben, { t: "move", slot: 1 });
    assert.deepEqual(seats(ann), ["Ann", "Ben", "Hard AI", "Hard AI"]);
    // Longer than a quiet object stays in memory.
    await sleep(12_000);
    ben.inbox.length = 0;
    ben.send({ t: "ready", ready: true });
    await ben.next((m) => m.t === "players");
    assert.deepEqual(ben.players.map((p) => [p.slot, p.ready]), [[0, false], [1, true], [2, true], [3, true]]);
    await change(ann, { t: "setup", fog: false });
    assert.equal(ben.settings.fog, false, "Ann is still the host");
    close(ann, ben);
  });
});
