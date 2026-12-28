// Crash reports under `wrangler dev`: the same crash gathers in one row with the browsers it
// came from and the build it was last seen in, nothing beyond the report's own fields is
// kept, and what is not a report, or comes too fast, is refused. The list answers only to its key. Run with `npm test`.

import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { anyPort } from "./harness.mjs";

const PORT = anyPort();
const BASE = `http://127.0.0.1:${PORT}`;
const KEY = "a-key-for-the-tests";
let dev;

before(async () => {
  mkdirSync(new URL("../../dist", import.meta.url), { recursive: true });
  dev = spawn("npx", ["wrangler", "dev", "--port", String(PORT), "--ip", "127.0.0.1", "--inspector-port", String(anyPort()), "--persist-to", `.wrangler/test-${PORT}`, "--var", `CRASH_LIST_KEY:${KEY}`], { stdio: ["ignore", "pipe", "pipe"], detached: true, env: { ...process.env, WRANGLER_SEND_METRICS: "false" } });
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

const SAFARI = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.0 Safari/605.1.15";
const CHROME = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36";
const IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 27_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.0 Mobile/15E148 Safari/604.1";
let address = 0;
const send = (more = {}, agent = SAFARI, from = `10.0.0.${++address}`) =>
  fetch(`${BASE}/api/crash`, {
    method: "POST",
    headers: { "user-agent": agent, "cf-connecting-ip": from },
    body: JSON.stringify({ kind: "panic", message: "index 7 is past the end, 5 at src/ui.rs:10:4", where: "wasm-function[12]", commit: "abcdef1", backend: "webgl2", tick: 900, options: ["map", "seed"], seconds: 95, ...more }),
  });
const ask = (hours, authorization = `Bearer ${KEY}`) => fetch(`${BASE}/api/crashes?hours=${hours}`, { headers: authorization ? { authorization } : {} });
const list = async (hours = 24) => (await ask(hours)).json();

test("the same crash gathers in one row, with its browsers", async () => {
  const first = await send();
  assert.equal(first.status, 200, await first.clone().text());
  const { id } = await first.json();
  // Another index, the same line of code.
  assert.equal((await (await send({ message: "index 31 is past the end, 30 at src/ui.rs:10:4" }, CHROME)).json()).id, id);
  assert.equal((await (await send({}, IPHONE)).json()).id, id);
  assert.notEqual((await (await send({ message: "index 7 is past the end, 5 at src/ui.rs:99:4" })).json()).id, id);
  assert.equal((await (await send({ commit: "1234567" })).json()).id, id);
  const crashes = await list();
  assert.equal(crashes.length, 2);
  assert.equal(crashes[0].id, id);
  assert.equal(crashes[0].count, 4);
  assert.equal(crashes[0].commit, "1234567");
  assert.deepEqual(crashes[0].browsers, { "Safari 27 on macOS": 2, "Chrome 143 on Windows": 1, "Safari 27 on iOS": 1 });
});

test("only a report's own fields are kept", async () => {
  await send({ message: "with extras", player: "someone", commit: "7654321" });
  const kept = (await list()).find((crash) => crash.message === "with extras");
  assert.deepEqual(Object.keys(kept).sort(), ["backend", "browsers", "commit", "count", "first", "id", "kind", "last", "message", "options", "seconds", "tick", "where"]);
});

test("what is not a report is refused", async () => {
  for (const wrong of [{ kind: "other" }, { message: "" }, { message: "x".repeat(1001) }, { commit: "__DEPLOYED_COMMIT__" }, { tick: -1 }, { options: "map" }, { where: null }]) {
    assert.equal((await send(wrong)).status, 400, JSON.stringify(wrong).slice(0, 60));
  }
  assert.equal((await send({ where: "x".repeat(20_000) })).status, 413);
  assert.equal((await fetch(`${BASE}/api/crash`)).status, 405);
  assert.equal((await ask("nope")).status, 400);
});

test("the list answers only to its key", async () => {
  await send({ message: "for the owner only" });
  for (const wrong of ["", "Bearer ", "Bearer another-key", `Bearer ${KEY}x`, KEY]) {
    const answer = await ask(24, wrong);
    assert.equal(answer.status, 401, wrong);
    assert.ok(!(await answer.text()).includes("for the owner only"));
  }
  assert.equal((await ask(24)).status, 200);
});

test("one address can send only a few a minute", async () => {
  const answers = [];
  for (let i = 0; i < 24; i++) answers.push((await send({ message: "over and over" }, SAFARI, "10.9.9.9")).status);
  // Twenty-four in a row fall in two minutes at most, ten to each.
  assert.ok(answers.filter((status) => status === 200).length <= 20 && answers.includes(429), answers.join(" "));
});
