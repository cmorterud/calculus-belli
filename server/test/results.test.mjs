// How a match's result is settled from what the players' games say (src/results.ts), and the ratings'
// arithmetic (src/glicko.ts). Run with `npm test`.

import { test } from "node:test";
import assert from "node:assert/strict";
import { LEAST_TURNS, settle, TOGETHER_MS } from "../src/results.ts";
import { after, NEW, rate } from "../src/glicko.ts";

const LATE = LEAST_TURNS + 5000;
const sat = (slot, more = {}) => ({ slot, left: false, ...more });
const says = (winner, tick = LATE) => ({ claim: { winner, tick } });
const gone = (turn, at = turn * 100, said = false) => ({ gone: { at, turn, said } });

test("everyone who is there has to say the same", () => {
  assert.equal(settle([sat(0), sat(1)], 1, false), null);
  assert.equal(settle([sat(0, says(0)), sat(1)], 1, false), null, "the other has yet to say");
  assert.deepEqual(settle([sat(0, says(0)), sat(1, says(0))], 1, false), { winner: 0, how: "played" });
  assert.deepEqual(settle([sat(0, says("draw")), sat(1, says("draw"))], 1, false), { winner: "draw", how: "played" });
  assert.deepEqual(settle([sat(0, says(0)), sat(1, says(1))], 1, false), { winner: null, how: "disputed" });
  assert.deepEqual(settle([sat(0, says(1)), sat(1, { computer: {} })], 1, false), { winner: 1, how: "played" }, "an AI says nothing");
});

test("a side that went for good has lost, whatever its AI does", () => {
  const left = { left: true, ...gone(LATE - 500, 0, true) };
  for (const winner of [0, 1]) assert.deepEqual(settle([sat(0, left), sat(1, says(winner))], 1, false), { winner: 1, how: "left" });
  assert.deepEqual(settle([sat(0, { ai: true, ...gone(LATE - 500) }), sat(1, says(0))], 1, false), { winner: 1, how: "left" });
  // On a side of two, one is enough to carry on.
  assert.deepEqual(settle([sat(0, left), sat(1, says(0)), sat(2, says(0)), sat(3, says(0))], 2, false), { winner: 0, how: "played" });
  assert.equal(settle([sat(0, left), sat(1)], 1, false), null, "they may yet come back");
});

test("a winner who closes the game at once has still won", () => {
  const left = { left: true, ...gone(LATE - 3, 0, true) };
  assert.deepEqual(settle([sat(0, left), sat(1, says(0))], 1, false), { winner: 0, how: "played" });
});

test("when nobody sees the match out, the first to go has lost", () => {
  const first = { left: true, ...gone(LATE, 1_000_000, true) };
  assert.deepEqual(settle([sat(0, first), sat(1, { left: true, ...gone(LATE + 9, 1_000_900, true) })], 1, true), { winner: 1, how: "left" });
  assert.deepEqual(settle([sat(0, gone(LATE, 0)), sat(1, gone(LATE + 300, TOGETHER_MS + 1))], 1, true), { winner: 1, how: "left" });
  assert.deepEqual(settle([sat(0, gone(LATE, 0)), sat(1, gone(LATE, TOGETHER_MS - 1))], 1, true), { winner: null, how: "unfinished" }, "both cut off at once, by the server restarting say");
  assert.deepEqual(settle([sat(0, { left: true, ...gone(LEAST_TURNS - 1, 0, true) }), sat(1, gone(LATE, 1e6))], 1, true), { winner: null, how: "unfinished" }, "too early to count");
  assert.deepEqual(settle([sat(0, { ...says(0), ...gone(LATE) }), sat(1, gone(LATE - 2))], 1, true), { winner: 0, how: "played" }, "the loser closed the page before saying so");
});

test("the paper's own example", () => {
  const player = { rating: 1500, deviation: 200, volatility: 0.06 };
  const matches = [
    [1400, 30, 1],
    [1550, 100, 0],
    [1700, 300, 0],
  ].map(([rating, deviation, score]) => ({ against: { rating, deviation, volatility: 0.06 }, score }));
  const now = rate(player, matches);
  assert.ok(Math.abs(now.rating - 1464.06) < 0.02, `${now.rating}`);
  assert.ok(Math.abs(now.deviation - 151.52) < 0.02, `${now.deviation}`);
  assert.ok(Math.abs(now.volatility - 0.05999) < 0.00001, `${now.volatility}`);
});

test("a rating settles with matches, and grows unsure without them", () => {
  let [ann, ben] = [NEW, NEW];
  for (let i = 0; i < 40; i++) {
    const score = i % 4 === 0 ? 0 : 1;
    [ann, ben] = [rate(ann, [{ against: ben, score }]), rate(ben, [{ against: ann, score: 1 - score }])];
  }
  assert.ok(ann.rating > ben.rating + 100 && ann.rating < 1800, `${ann.rating} ${ben.rating}`);
  assert.ok(ann.deviation < 110 && ann.deviation >= 45);
  const year = after(365, { rating: 1600, deviation: 60, volatility: 0.06 });
  assert.ok(Math.abs(year.deviation - 110) < 0.01 && year.rating === 1600);
  assert.equal(after(1e6, ann).deviation, NEW.deviation);
});
