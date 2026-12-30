// What a page sends for the player counts (assets/web/player-counts.js), run here with a page and a
// clock made up: the minutes a match was really played, and how an open game says it is open.

import { readFileSync } from "node:fs";
import { test } from "node:test";
import assert from "node:assert/strict";
import vm from "node:vm";

const SCRIPT = readFileSync(new URL("../../assets/web/player-counts.js", import.meta.url), "utf8");

/** A game's page, drawn, and what it has sent as "event detail". */
function open(search, saved = "") {
  const sent = [];
  const minutes = [];
  let drawn = () => {};
  const page = {
    URL, URLSearchParams,
    location: new URL(`https://calculusbelli.com/${search}`),
    history: { state: null, replaceState() {} },
    localStorage: { getItem: () => saved },
    performance: { now: () => 4_000, getEntriesByType: () => [] },
    fetch: async (_, { body }) => void sent.push(...JSON.parse(body).events.map(({ event, detail }) => `${event} ${detail}`.trim())),
    setTimeout: (run) => (run(), 0), // Batches go at once.
    clearTimeout() {},
    setInterval: (run) => minutes.push(run),
    addEventListener() {},
    MutationObserver: class {
      constructor(run) { drawn = run; }
      observe() {}
      disconnect() {}
    },
    document: { currentScript: { dataset: { counts: "on", page: "game" } }, referrer: "", visibilityState: "visible", documentElement: { classList: { contains: () => true } }, addEventListener() {} },
  };
  page.window = page;
  vm.runInNewContext(SCRIPT, page);
  drawn();
  return { page, sent, count: page.simCount, minute: () => minutes.forEach((run) => run()), take: () => sent.splice(0) };
}

test("a match is played for the minutes that had an order, and one left running for none", () => {
  const { count, minute, take } = open("?map=skirmish&ai=easy");
  assert.deepEqual(take(), ["visit", "play", "drawn 3-5", "now arrived"]);
  count("start");
  for (let i = 0; i < 5; i++) minute();
  assert.deepEqual(take(), ["start", "now idle"]);
  for (let i = 0; i < 5; i++) {
    count("order");
    count("order");
    if (i === 2) count("fighting");
    minute();
  }
  assert.deepEqual(take(), ["order", "active 1", "active 3", "active 5", "now fighting"]);
  count("end", "won:easy");
  count("order");
  minute();
  assert.deepEqual(take(), ["end won:easy"], "nothing after the end is play");
  // Played again on the same page: from nothing.
  count("start");
  count("order");
  minute();
  assert.deepEqual(take(), ["play", "drawn", "start", "order", "active 1"]);
});

test("a game behind another tab isn't being played, unless it gets orders", () => {
  const { page, count, minute, take } = open("?map=skirmish");
  page.document.visibilityState = "hidden";
  take();
  for (let i = 0; i < 5; i++) minute();
  assert.deepEqual(take(), []);
  count("order");
  for (let i = 0; i < 5; i++) minute();
  assert.deepEqual(take(), ["order", "active 1", "now orders"]);
});

test("someone watching is said to watch, and whoever turned counting off sends nothing", () => {
  const watching = open("?watch");
  watching.take();
  for (let i = 0; i < 5; i++) watching.minute();
  assert.deepEqual(watching.take(), ["now watching"]);
  const off = open("?map=skirmish", "player_counts = false\n");
  off.count("start");
  off.count("order");
  for (let i = 0; i < 5; i++) off.minute();
  assert.deepEqual(off.sent, []);
});
