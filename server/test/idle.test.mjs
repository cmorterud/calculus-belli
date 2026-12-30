// What a match costs when nothing happens in it, and what it does when it may store no more: a waiting
// room and a result left on the screen let Cloudflare put the match away (after ten quiet seconds, here
// too) and are the same when it comes back. Run with `npm test`.

import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { Relay, sleep } from "./harness.mjs";

/** Longer than a quiet object stays in memory. */
const PUT_AWAY_MS = 12_000;
const relay = new Relay(undefined, 1000, ["RESULT_MS:1000"]);
const full = new Relay(undefined, 1000, [], "test/no-writes.ts");

before(() => Promise.all([relay.start(), full.start()]));
after(() => {
  relay.stop();
  full.stop();
});

/** Two players in a match that has started. */
async function started(on, from) {
  const match = await on.createMatch();
  const players = [on.client(match.id), on.client(match.id)];
  const seats = [];
  for (const [n, player] of players.entries()) {
    await player.hello(["Ann", "Ben"][n], from);
    seats.push(await player.next((m) => m.t === "welcome"));
    player.ready();
  }
  for (const player of players) await player.next((m) => m.t === "start");
  return { match, players, seats };
}
const turns = (player) => player.inbox.filter((m) => m.t === "turn");

test("a waiting room is as it was after its match was put away", { concurrency: true }, async () => {
  const match = await relay.createMatch();
  const ann = relay.client(match.id);
  await ann.hello("Ann");
  await ann.next((m) => m.t === "welcome");
  ann.ready();
  await sleep(PUT_AWAY_MS);
  const ben = relay.client(match.id);
  await ben.hello("Ben");
  const { slot, players } = await ben.next((m) => m.t === "welcome");
  assert.equal(slot, 1);
  assert.deepEqual(players.map((p) => [p.name, p.connected, p.ready]), [["Ann", true, true], ["Ben", true, false]]);
  await ann.next((m) => m.t === "players" && m.players.length === 2);
  ben.ready();
  for (const player of [ann, ben]) await player.next((m) => m.t === "start");
  await ann.next((m) => m.t === "turn");
});

test("a decided match stops its clock, and still answers, talks and makes a rematch", async () => {
  const { match, players: [ann, ben], seats } = await started(relay, 0);
  for (const player of [ann, ben]) player.send({ t: "ping", id: 1, tick: 5, out: true });
  await sleep(2500);
  const last = turns(ann).at(-1).turn;
  await sleep(PUT_AWAY_MS);
  assert.equal(turns(ann).at(-1).turn, last, "no turns once the result has stood a while");
  assert.equal((await (await fetch(`${relay.base}/api/matches/${match.id}`)).json()).turn, last + 1, "and none skipped");

  ann.send({ t: "chat", team: false, text: "gg" });
  assert.equal((await ben.next((m) => m.t === "chat")).text, "gg");
  ben.send({ t: "rematch" });
  assert.deepEqual((await ann.next((m) => m.t === "rematch")).asked, [1]);

  // Ben reloads the page and plays it all again, from a clock that runs until he has seen the end too.
  ben.socket.close();
  const again = relay.client(match.id, seats[1].token);
  await again.hello("Ben", 0);
  assert.equal((await again.next((m) => m.t === "catchup")).next_turn, last + 1);
  assert.equal((await again.next((m) => m.t === "turn")).turn, last + 1);
});

test("a match goes on when its turns can no longer be stored, and a player who drops still gets them", async () => {
  const { match, players: [ann, ben], seats } = await started(full);
  ann.send({ t: "orders", seq: 0, commands: ["one"] });
  const { turn } = await ben.next((m) => m.t === "turn" && m.commands.length > 0);
  await ben.next((m) => m.t === "turn" && m.turn > turn + 5);
  ben.socket.close();
  const again = full.client(match.id, seats[1].token);
  await again.hello("Ben");
  assert.deepEqual((await again.next((m) => m.t === "catchup")).turns, [{ turn, commands: [{ player: 0, command: "one" }] }]);
});

test("a match that falls over sends its players to connect again, and goes on", async () => {
  const { match, players: [ann, ben], seats } = await started(full, 0);
  await ann.next((m) => m.t === "turn" && m.turn > 5);
  const closed = [ann, ben].map((player) => new Promise((resolve) => player.socket.addEventListener("close", resolve)));
  ann.send({ t: "fall over" });
  await sleep(300);
  // Whatever became of the sockets: a ping wakes the match, if they are still open.
  for (const player of [ann, ben]) if (player.socket.readyState === WebSocket.OPEN) player.send({ t: "ping", id: 2, tick: 6 });
  await Promise.race([Promise.all(closed), sleep(5000).then(() => assert.fail("a player was left on a dead connection"))]);
  const back = [];
  for (const [n, seat] of seats.entries()) {
    const player = full.client(match.id, seat.token);
    await player.hello(["Ann", "Ben"][n], 6);
    back.push(player);
  }
  for (const player of back) player.send({ t: "ping", id: 1, tick: 26 });
  await back[0].next((m) => m.t === "turn");
});
