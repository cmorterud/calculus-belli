// The relay when things go wrong: a player goes silent without closing the connection, reloads
// far into a match, plays on a machine that cannot keep up, or leaves; the relay restarts; the
// games stop matching. Its fake clients ping, as the game does, and say how far they have played.
// Each test has a match of its own, so they run side by side.

import { describe, test, before, after } from "node:test";
import assert from "node:assert/strict";
import { Relay, WAIT_MS, sleep } from "./harness.mjs";

const relay = new Relay();
before(() => relay.start());
after(() => relay.stop());

/** A client that plays: it takes every turn as it comes, and pings with the tick it is at. */
function player(id, token, name) {
  const link = relay.client(id, token);
  const game = Object.assign(link, { known: 0, tick: 0, turns: new Map(), gaps: [], repeats: [], pinging: true, slow: null, out: false });
  const take = (turn, commands) => {
    if (turn < game.known) game.repeats.push(turn);
    if (turn > game.known) game.gaps.push(turn);
    game.known = turn + 1;
    if (commands.length) game.turns.set(turn, commands);
  };
  link.socket.addEventListener("message", (event) => {
    const m = JSON.parse(event.data);
    if (m.t === "turn") take(m.turn, m.commands);
    if (m.t === "catchup") {
      for (const t of m.turns) game.turns.set(t.turn, t.commands);
      game.known = Math.max(game.known, m.next_turn);
    }
    if (game.slow === null) game.tick = game.known;
  });
  game.timer = setInterval(() => {
    if (game.slow !== null) game.tick = Math.min(game.known, game.tick + game.slow);
    if (game.pinging && link.socket.readyState === 1) link.send({ t: "ping", id: 1, tick: game.tick, out: game.out });
  }, 200);
  game.timer.unref();
  game.close = () => {
    clearInterval(game.timer);
    link.socket.close();
  };
  game.join = async (from = 0) => {
    await link.hello(name, from);
    game.known = Math.max(game.known, from);
    game.welcome = await link.next((m) => m.t === "welcome");
    return game;
  };
  /** Who the AI commands for, by the turns so far. */
  game.ai = () => {
    const ai = new Set();
    for (const [, commands] of [...game.turns].sort(([a], [b]) => a - b)) for (const c of commands) if (c.control) ai[c.control === "ai" ? "add" : "delete"](c.player);
    return [...ai];
  };
  return game;
}

async function started() {
  const match = await relay.createMatch();
  const a = await player(match.id, undefined, "Ann").join();
  const b = await player(match.id, undefined, "Ben").join();
  a.ready();
  b.ready();
  await a.next((m) => m.t === "turn");
  return { id: match.id, a, b };
}

const until = async (what, done, timeout = 8000) => {
  for (const end = Date.now() + timeout; !done(); await sleep(20)) assert.ok(Date.now() < end, `timed out: ${what}`);
};
const finish = (...games) => games.forEach((game) => game.close());

describe("a match on bad connections", { concurrency: true }, () => {
  test("a player who goes silent is waited for, then the AI has their units until they are back", async () => {
    const { a, b } = await started();
    await sleep(500);
    b.pinging = false; // Ben's socket stays open, as when a phone loses its signal.
    const paused = await a.next((m) => m.t === "paused", 7000);
    assert.deepEqual(paused.waiting.map((w) => [w.name, w.why]), [["Ben", "away"]]);
    await a.next((m) => m.t === "players" && m.players.some((p) => p.slot === 1 && !p.connected));
    await a.next((m) => m.t === "resumed", WAIT_MS + 2000);
    await until("the AI takes over", () => a.ai().includes(1));
    // What Ben sends meanwhile goes nowhere.
    b.send({ t: "orders", commands: ["late"], seq: 0 });
    await sleep(300);
    b.pinging = true;
    await until("Ben has his units back", () => a.ai().length === 0);
    b.send({ t: "orders", commands: ["mine"], seq: 1 });
    await until("Ben's orders count again", () => [...a.turns.values()].flat().some((c) => c.command === "mine"));
    assert.ok(![...a.turns.values()].flat().some((c) => c.command === "late"));
    assert.deepEqual([...b.turns], [...a.turns]);
    finish(a, b);
  });

  test("the match waits for a player who plays it again from the start after a reload", async () => {
    const { id, a, b } = await started();
    await until("5 s of play", () => a.known > 50);
    b.close();
    const back = player(id, b.welcome.token, "Ben");
    back.slow = 5; // 25 ticks a second: two seconds to catch up.
    await back.join();
    const paused = await a.next((m) => m.t === "paused");
    assert.deepEqual(paused.waiting.map((w) => [w.name, w.why]), [["Ben", "behind"]]);
    const at = a.known;
    await a.next((m) => m.t === "resumed");
    assert.ok(a.known <= at + 1 && at - back.tick <= 20, `held at ${at}, went on at ${a.known} with Ben at ${back.tick}`);
    assert.deepEqual(a.ai(), []);
    finish(a, back);
  });

  test("the clock slows down for a machine that cannot keep up, and no other", async () => {
    const { a, b } = await started();
    // Five ticks a second, of the ten there should be. A whole number each ping, as the game sends: the
    // relay takes no other, and would hold the match for a player it never hears from.
    b.slow = 1;
    await until("Ben has caught up once", () => b.known > 5);
    const pace = await a.next((m) => m.t === "pace", 15000);
    assert.deepEqual(pace.slowed_for.map((p) => p.name), ["Ben"]);
    await sleep(6000);
    const from = a.known;
    await sleep(3000);
    const rate = (a.known - from) / 3;
    // About 7.3 by now, on its way down to half speed, five a second, which is as slow as it goes (SLOWEST)
    // and where it gets to sooner when this machine is busy too. Which turns fall inside three seconds is a
    // third more or less.
    assert.ok(rate > 4.5 && rate < 8.7, `${rate} turns a second`);
    assert.ok(b.known - b.tick < 100, `Ben is ${b.known - b.tick} behind`);
    b.slow = null;
    assert.deepEqual((await a.next((m) => m.t === "pace")).slowed_for, []);
    finish(a, b);
  });

  test("a player who leaves hands their units to the AI; one who is out of the match does not", async () => {
    const { a, b } = await started();
    b.send({ t: "leave" });
    await until("the AI takes over", () => a.ai().includes(1), 2000);
    assert.ok((await a.next((m) => m.t === "players" && m.players[1]?.ai)).players[1].left);
    finish(a, b);

    const other = await started();
    other.b.out = true;
    await sleep(500);
    other.b.close();
    await sleep(3500);
    assert.ok(!other.a.inbox.some((m) => m.t === "paused"), "waited for a player who is out");
    assert.deepEqual(other.a.ai(), []);
    finish(other.a);
  });

  test("orders sent twice count once, and a great many at once all arrive", async () => {
    const { id, a, b } = await started();
    b.send({ t: "orders", commands: ["one", "two"], seq: 0 });
    await until("the orders", () => a.turns.size > 0);
    b.close();
    const back = await player(id, b.welcome.token, "Ben").join(b.known);
    back.send({ t: "orders", commands: ["one", "two", "three"], seq: 0 });
    back.send({ t: "orders", commands: Array.from({ length: 700 }, (_, n) => n), seq: 3 });
    await sleep(800);
    const mine = [...a.turns.values()].flat().map((c) => c.command);
    assert.deepEqual(mine, ["one", "two", "three", ...Array.from({ length: 700 }, (_, n) => n)]);
    finish(a, back);
  });

  test("two players who ask for a rematch at once get the same one", async () => {
    const { a, b } = await started();
    a.send({ t: "rematch" });
    b.send({ t: "rematch" });
    const both = (m) => m.t === "rematch" && m.asked.length === 2;
    const [one, two] = await Promise.all([a.next(both), b.next(both)]);
    assert.equal(one.match_id, two.match_id);
    const ids = [...a.inbox, ...b.inbox].filter((m) => m.t === "rematch").map((m) => m.match_id);
    assert.ok(ids.every((id) => id === one.match_id), "two rematches were made");
    finish(a, b);
  });

  test("a tick is checked only for those who were compared", async () => {
    const { id, a, b } = await started();
    await until("some play", () => a.known > 30);
    b.close();
    const back = player(id, b.welcome.token, "Ben");
    back.slow = 0; // Not caught up at all yet.
    await back.join();
    a.send({ t: "hash", tick: 100, checksum: "x", round: 0 });
    await a.next((m) => m.t === "checked");
    await sleep(200);
    assert.ok(!back.inbox.some((m) => m.t === "checked"), "told of a check it had no part in");
    back.send({ t: "hash", tick: 100, checksum: "x", round: 0 });
    assert.equal((await back.next((m) => m.t === "checked")).tick, 100);
    finish(a, back);
  });

  test("games that differ go back once, and are told when that does not help", async () => {
    const { a, b } = await started();
    const report = (tick, one, two, round) => [[a, one], [b, two]].forEach(([game, checksum]) => game.send({ t: "hash", tick, checksum, round }));
    report(100, "x", "x", 0);
    assert.equal((await b.next((m) => m.t === "checked")).tick, 100);
    report(200, "x", "y", 0);
    const first = await a.next((m) => m.t === "desync");
    assert.deepEqual([first.tick, first.round, first.lasting], [200, 1, false]);
    // One still on its way from before does not count. The log from the checked tick is there to play again.
    a.send({ t: "hash", tick: 300, checksum: "stale", round: 0 });
    a.send({ t: "log", from: 100 });
    assert.equal((await a.next((m) => m.t === "catchup")).round, 1);
    report(200, "x", "x", 1);
    report(300, "x", "x", 1);
    await a.next((m) => m.t === "checked" && m.tick === 300);
    report(400, "x", "y", 1);
    assert.equal((await a.next((m) => m.t === "desync")).lasting, false);
    report(400, "x", "y", 2);
    assert.equal((await a.next((m) => m.t === "desync")).lasting, true);
    finish(a, b);
  });
});

test("a match goes on after the relay restarts, with no turn's number used twice", async () => {
  const { id, a, b } = await started();
  a.send({ t: "orders", commands: ["before"], seq: 0 });
  await until("some play", () => a.known > 35);
  relay.stop("SIGKILL");
  await sleep(500);
  await relay.start();
  const played = a.known;
  const back = await player(id, a.welcome.token, "Ann").join(a.known);
  await until("the log", () => back.known > played);
  // Ben is waited for, though the relay never saw him go.
  await back.next((m) => m.t === "paused", 4000);
  const ben = await player(id, b.welcome.token, "Ben").join(b.known);
  await back.next((m) => m.t === "resumed");
  ben.send({ t: "orders", commands: ["after"], seq: 0 });
  await until("orders after it", () => [...back.turns.values()].flat().some((c) => c.command === "after"));
  const [turn] = [...back.turns].find(([, commands]) => commands.some((c) => c.command === "after"));
  assert.ok(turn >= played, `turn ${turn} was used again after ${played}`);
  assert.deepEqual([...back.repeats, ...back.gaps], []);
  // Ben is beaten and closes the game. The relay still knows that after it restarts again.
  ben.out = true;
  await sleep(600);
  ben.close();
  relay.stop("SIGKILL");
  await sleep(500);
  await relay.start();
  const last = await player(id, a.welcome.token, "Ann").join(back.known);
  await sleep(3000);
  assert.ok(!last.inbox.some((m) => m.t === "paused"), "waited for a player who is out");
  finish(back, last);
});
