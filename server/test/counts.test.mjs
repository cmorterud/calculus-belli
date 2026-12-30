// Player counts under `wrangler dev`: what happened adds up by day, nothing else sent along is
// kept, and what is not a count, or comes too fast, is refused. The sums answer only to the
// private page's key. Run with `npm test`.

import { spawn } from "node:child_process";
import { mkdirSync, readdirSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { anyPort } from "./harness.mjs";

const PORT = anyPort();
const BASE = `http://127.0.0.1:${PORT}`;
const KEPT = `.wrangler/test-${PORT}`;
let dev;

before(async () => {
  mkdirSync(new URL("../../dist", import.meta.url), { recursive: true });
  dev = spawn("npx", ["wrangler", "dev", "--port", String(PORT), "--ip", "127.0.0.1", "--inspector-port", String(anyPort()), "--persist-to", KEPT], { stdio: ["ignore", "pipe", "pipe"], detached: true, env: { ...process.env, WRANGLER_SEND_METRICS: "false" } });
  let log = "";
  dev.stdout.on("data", (d) => (log += d));
  dev.stderr.on("data", (d) => (log += d));
  for (let i = 0; i < 120; i++) {
    try {
      if ((await fetch(`${BASE}/api/health`)).ok) return;
    } catch {}
    await new Promise((resolve) => setTimeout(resolve, 500));
  }
  throw new Error(`wrangler dev did not start:\n${log}`);
});

after(() => dev && process.kill(-dev.pid, "SIGTERM"));

const FIREFOX = "Mozilla/5.0 (X11; Linux x86_64; rv:140.0) Gecko/20100101 Firefox/140.0";
const IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 27_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.0 Mobile/15E148 Safari/604.1";
let address = 0;
const send = (events, agent = FIREFOX, from = `10.0.0.${++address}`) =>
  fetch(`${BASE}/api/counts`, { method: "POST", headers: { "user-agent": agent, "cf-connecting-ip": from }, body: JSON.stringify({ events }) });
const ask = (key, days = 7) => fetch(`${BASE}/api/counts?days=${days}`, { headers: key ? { authorization: `Bearer ${key}` } : {} });

/** Every row the counts have written, as whoever opens Cloudflare's Data Studio would see them. */
const stored = (table) => {
  const folder = `${KEPT}/v3/do/calculus-belli-PlayerCounts`;
  const file = readdirSync(folder).find((name) => /^[0-9a-f]{64}\.sqlite$/.test(name));
  const db = new DatabaseSync(`${folder}/${file}`, { readOnly: true });
  try {
    return db.prepare(`SELECT * FROM ${table}`).all();
  } finally {
    db.close();
  }
};
const key = () => stored("private_page")[0].link.split("#key=")[1];

test("the private page's link is made with the first count, and only its key opens the sums", async () => {
  assert.equal((await send([{ event: "visit", detail: "reddit" }])).status, 200);
  const [{ link }] = stored("private_page");
  assert.match(link, /^https:\/\/[^/]+\/counts\/#key=[0-9a-f]{40}$/);
  assert.equal((await ask()).status, 401);
  assert.equal((await ask("0".repeat(40))).status, 401);
  assert.equal((await ask(key())).status, 200);
  assert.equal((await ask(key(), 5000)).status, 400);
});

test("what happened adds up, and a browser is kept as its name and system", async () => {
  const match = { mode: "guided", nth: 1 };
  for (let i = 0; i < 2; i++) assert.equal((await send([{ event: "play", mode: "guided" }, { event: "drawn", mode: "guided", detail: "3-5" }, { event: "start", ...match }, { event: "minute", ...match, detail: "10" }])).status, 200);
  await send([{ event: "visit", detail: "reddit" }], IPHONE);
  const { sums, daily, to } = await (await ask(key())).json();
  const n = (event, detail = "") => sums.filter((sum) => sum.event === event && sum.detail === detail).reduce((all, sum) => all + sum.n, 0);
  assert.equal(n("play"), 2);
  assert.equal(n("play_browser", "Firefox on Linux"), 2);
  assert.equal(n("drawn_browser", "Firefox on Linux"), 2);
  assert.equal(n("visit", "reddit"), 2);
  assert.equal(n("phone", "reddit"), 1, "a phone is a visit too");
  assert.deepEqual(sums.find((sum) => sum.event === "start"), { event: "start", mode: "guided", nth: 1, detail: "", n: 2 });
  assert.ok(daily.some((row) => row.day === to && row.event === "play" && row.mode === "guided" && row.n === 2));
});

test("counts are written by themselves, before the object is put away", async () => {
  await send([{ event: "minute", mode: "campaign", nth: 3, detail: "60" }]);
  await new Promise((resolve) => setTimeout(resolve, 5000));
  assert.equal(stored("counts").find((row) => row.mode === "campaign")?.n, 1);
});

test("nothing is kept but the day, what happened and how often", async () => {
  await send([{ event: "shared", name: "Cody", detail: "" }], FIREFOX, "203.0.113.77");
  await (await ask(key())).json(); // Reading writes what was waiting.
  const rows = stored("counts");
  assert.deepEqual(Object.keys(rows[0]), ["day", "event", "mode", "nth", "detail", "n"]);
  assert.doesNotMatch(JSON.stringify(rows), /Cody|203\.0\.113|Mozilla|140/);
});

test("what is not a count is refused, crawlers are left out, and one address only counts so much", async () => {
  for (const events of [[], [{ event: "nonsense" }], [{ event: "toString" }], [{ event: "visit", detail: "<b>" }], [{ event: "start", mode: "chess" }], [{ event: "start", nth: 9 }], [null], Array(41).fill({ event: "shared" })]) {
    assert.equal((await send(events)).status, 400, JSON.stringify(events).slice(0, 80));
  }
  assert.deepEqual(await (await send([{ event: "invite" }], "Mozilla/5.0 (compatible; Googlebot/2.1)")).json(), { counted: 0 });
  // Two minutes' worth, in case the minute turns part way.
  const answers = [];
  for (let i = 0; i < 61; i++) answers.push((await send([{ event: "invite_filled" }], FIREFOX, "10.9.9.9")).status);
  assert.ok(answers.includes(429));
});

test("a day counts only so many links' names, and the rest as other", async () => {
  for (let i = 0; i < 3; i++) await send(Array.from({ length: 30 }, (_, j) => ({ event: "visit", detail: `made-up-${i}-${j}` })));
  const { sums } = await (await ask(key())).json();
  const tags = sums.filter((sum) => sum.event === "visit");
  assert.ok(tags.length <= 61, `${tags.length} names`);
  assert.ok(tags.find((sum) => sum.detail === "other").n >= 30);
});

test("who is playing now adds up from games saying they are open, and is kept apart from the sums", async () => {
  const now = (mode, detail) => ({ event: "now", mode, detail });
  assert.equal((await send([now("guided", "arrived")])).status, 200);
  assert.equal((await send([now("guided", "arrived")])).status, 200);
  // One game says so once at a time, whatever it sends.
  assert.equal((await send(Array(5).fill(now("online", "fighting")))).status, 200);
  assert.equal((await send([now("ai", "winning")])).status, 400);
  assert.equal((await send([{ event: "peak" }])).status, 400, "only the server makes a peak");
  const { playing, hour, sums, daily, to } = await (await ask(key())).json();
  assert.deepEqual(playing, [{ mode: "guided", doing: "arrived", n: 2 }, { mode: "online", doing: "fighting", n: 1 }]);
  assert.equal(hour.length, 12);
  assert.equal(hour.at(-1), 3);
  assert.ok(!sums.some((sum) => sum.event === "now" || sum.event === "peak"));
  assert.deepEqual(daily.filter((row) => row.event === "peak"), [{ day: to, event: "peak", mode: "", n: 3 }]);
  assert.deepEqual(Object.keys(stored("playing")[0]), ["at", "mode", "doing", "n"]);
});

test("a day's orders and minutes played come by kind of match", async () => {
  const match = { mode: "guided", nth: 1 };
  await send([{ event: "order", ...match }, { event: "active", ...match, detail: "1" }, { event: "active", ...match, detail: "5" }]);
  const { daily } = await (await ask(key())).json();
  assert.equal(daily.find((row) => row.event === "order" && row.mode === "guided")?.n, 1);
  assert.equal(daily.find((row) => row.event === "active" && row.mode === "guided")?.n, 1, "five minutes only");
});

test("the owner's connection is left out from when they say so, and its address isn't kept", async () => {
  const me = "198.51.100.23";
  const set = (counted, withKey = key(), from = me) => fetch(`${BASE}/api/counts/me`, { method: "PUT", headers: { "cf-connecting-ip": from, ...(withKey && { authorization: `Bearer ${withKey}` }) }, body: JSON.stringify({ counted }) });
  const shared = async (from = me) => {
    const { sums, you } = await (await fetch(`${BASE}/api/counts?days=1`, { headers: { authorization: `Bearer ${key()}`, "cf-connecting-ip": from } })).json();
    return [sums.find((sum) => sum.event === "invite")?.n ?? 0, you.counted];
  };
  const visit = (from) => send([{ event: "invite" }, { event: "now", mode: "ai", detail: "arrived" }], FIREFOX, from).then((response) => response.json());
  assert.equal((await set(false, null)).status, 401);
  assert.equal((await set("no")).status, 400);
  assert.deepEqual(await visit(me), { counted: 2 });
  assert.deepEqual(await shared(), [1, true]);
  assert.deepEqual(await (await set(false)).json(), { counted: false, leftOut: 1 });
  assert.deepEqual(await visit(me), { counted: 0 });
  assert.deepEqual(await shared(), [1, false], "what came before stays");
  assert.deepEqual(await visit("198.51.100.24"), { counted: 2 }, "nobody else is left out");
  assert.deepEqual(await shared("198.51.100.24"), [2, true]);
  assert.match(JSON.stringify(stored("left_out")), /^\[\{"hash":"[0-9a-f]{64}"\}\]$/);
  assert.deepEqual(await (await set(true)).json(), { counted: true, leftOut: 0 });
  assert.deepEqual(await visit(me), { counted: 2 });
  // A home's IPv6 addresses change within its network.
  await set(false, key(), "2001:db8:1:2:aaaa::1");
  assert.deepEqual(await visit("2001:db8:1:2:bbbb::9"), { counted: 0 });
  assert.deepEqual(await visit("2001:db8:1:3::1"), { counted: 2 });
});
