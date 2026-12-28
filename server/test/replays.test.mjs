// Shared replays under `wrangler dev`, with its local R2: a replay shared gets a link, the same
// replay shared again gets the same link, its page carries the link preview and plays it, its
// file comes back byte for byte, and what is not a replay is refused. Run with `npm test`.

import { spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { gzipSync } from "node:zlib";
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { anyPort } from "./harness.mjs";

const PORT = Number(process.env.REPLAYS_PORT) || anyPort();
/** The unit data the site in ../dist plays, as examples/site.rs writes it. Where no site has been
 *  built, the tests stand one in: 2^63 + 1, which a JSON number cannot hold exactly. */
const UNITS_FILE = new URL("../../dist/units-hash.txt", import.meta.url);
const built = existsSync(UNITS_FILE);
const UNITS = BigInt(`0x${built ? readFileSync(UNITS_FILE, "utf8").trim() : "8000000000000001"}`);
const BASE = `http://127.0.0.1:${PORT}`;
let dev;

before(async () => {
  if (process.env.REPLAYS_PORT) return;
  mkdirSync(new URL("../../dist", import.meta.url), { recursive: true });
  if (!built) writeFileSync(UNITS_FILE, UNITS.toString(16).padStart(16, "0"));
  dev = spawn("npx", ["wrangler", "dev", "--port", String(PORT), "--ip", "127.0.0.1", "--inspector-port", String(anyPort()), "--persist-to", `.wrangler/test-${PORT}`], { stdio: ["ignore", "pipe", "pipe"], detached: true, env: { ...process.env, WRANGLER_SEND_METRICS: "false" } });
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

after(() => {
  if (!dev) return;
  process.kill(-dev.pid, "SIGTERM");
  if (!built) rmSync(UNITS_FILE);
});

/** A replay file as the game writes one (crates/sim-core/src/replay.rs), gzip'd JSON. */
function replay(seed = 7, { units = UNITS, map = { Bundled: { name: "highland" } }, ticks = [{ tick: 3, commands: [] }] } = {}) {
  const json = {
    header: { format: 1, game_version: "0.1.0", units_hash: "UNITS", seed, map, per_team: 1, fog: true, players: [{ slot: 0, name: "Player", team: "Blue" }, { slot: 1, name: "Red <AI>", team: "Red" }] },
    ticks,
    checksums: [1, 2],
    end: { tick: 14230, checksum: null, result: { Winner: "Blue" } },
  };
  return gzipSync(Buffer.from(JSON.stringify(json).replace('"UNITS"', String(units))));
}

const post = (body) => fetch(`${BASE}/api/replays`, { method: "POST", body });

test("a shared replay gets a link, and the same replay the same link", async () => {
  const bytes = replay();
  const first = await post(bytes);
  assert.equal(first.status, 200, await first.clone().text());
  const { id, url } = await first.json();
  assert.match(id, /^[a-z2-9]{10}$/);
  // wrangler dev answers as the custom domain (wrangler.toml), so only the path is checked.
  assert.ok(url.endsWith(`/r/${id}`), url);
  const again = await (await post(bytes)).json();
  assert.equal(again.id, id);
  const other = await (await post(replay(8))).json();
  assert.notEqual(other.id, id);
});

test("its page carries the link preview and plays it, and its file comes back whole", async () => {
  const bytes = replay(9);
  const { id } = await (await post(bytes)).json();
  const page = await fetch(`${BASE}/r/${id}`);
  assert.equal(page.status, 200);
  const html = await page.text();
  assert.match(html, /<meta property="og:title" content="Highland 1v1: Player vs Red &lt;AI&gt;, Player won \(23:43\)">/);
  assert.ok(new RegExp(`<meta property="og:image" content="https?://[^"]+/r/${id}/preview.png">`).test(html), "the preview is its own picture");
  assert.match(html, /<meta name="twitter:card" content="summary_large_image">/);
  assert.ok(html.includes(`href="/?replay=${encodeURIComponent(`/r/${id}/replay.simreplay`)}"`), "Watch plays it in the game");
  assert.ok(!html.includes("<AI>"), "names are escaped");
  const file = await fetch(`${BASE}/r/${id}/replay.simreplay`);
  assert.equal(file.status, 200);
  assert.deepEqual(Buffer.from(await file.arrayBuffer()), bytes);
});

/** A picture's width and height, if it is a PNG. */
async function pictureOf(id) {
  const response = await fetch(`${BASE}/r/${id}/preview.png`);
  assert.equal(response.status, 200);
  assert.equal(response.headers.get("content-type"), "image/png");
  const png = Buffer.from(await response.arrayBuffer());
  assert.equal(png.subarray(1, 4).toString(), "PNG");
  return { width: png.readUInt32BE(16), height: png.readUInt32BE(20), bytes: png };
}

test("its picture draws what the match's orders did", async () => {
  const at = (x, y) => [x * 4096, y * 4096];
  const ticks = [
    { tick: 1, commands: [{ player: 0, command: { Build: { units: [1], blueprint: 5, cell_x: 100, cell_y: 100, queued: false } } }] },
    { tick: 900, commands: [{ player: 0, command: { AttackMove: { units: [2, 3, 4], goal: at(8000, 8000) } } }] },
    { tick: 950, commands: [{ player: 1, command: { Faced: { facing: at(1, 0), order: { Move: { units: [9], goal: at(3000, 9000) } } } } }] },
  ];
  const quiet = await (await post(replay(20))).json();
  const busy = await (await post(replay(20, { ticks }))).json();
  const [a, b] = [await pictureOf(quiet.id), await pictureOf(busy.id)];
  assert.deepEqual([b.width, b.height], [1200, 630]);
  assert.notDeepEqual(a.bytes, b.bytes);
});

test("orders that make no sense, odd names and unknown maps still give a picture", async () => {
  const commands = [null, {}, { player: 0 }, { player: 7, command: { Move: {} } }, { player: 0, command: "Stop" }, { player: 0, command: { Move: { units: "x", goal: [1] } } }, { player: 0, command: { Build: { cell_x: null, cell_y: 1e308 } } }, { player: 0, command: { Faced: { order: { Faced: { order: null } } } } }];
  for (const map of ["Skirmish", "Playtest", { Custom: { toml: "size_km = 10" } }, { Generated: { choices: { kind: "islands" } } }, { Bundled: { name: "<not a map>\u0001" } }]) {
    const { id, error } = await (await post(replay(30, { map, ticks: [{ tick: 1, commands }, null, { tick: 2 }] }))).json();
    assert.ok(id, error);
    assert.equal((await pictureOf(id)).width, 1200);
  }
});

test("a replay from before the units changed says so instead of offering to play", async () => {
  const page = async (units, seed) => {
    const { id } = await (await post(replay(seed, { units }))).json();
    return (await fetch(`${BASE}/r/${id}`)).text();
  };
  const same = await page(UNITS, 40);
  const other = await page(UNITS - 1n, 41);
  assert.ok(same.includes("/?replay="), "the same units play");
  assert.ok(!other.includes("/?replay="), "other units do not");
  assert.match(other, /The units have changed since this match was played/);
});

test("the desktop shares through a WebSocket", async () => {
  const bytes = replay(10);
  const socket = new WebSocket(`ws://127.0.0.1:${PORT}/api/replays/upload`);
  socket.binaryType = "arraybuffer";
  const answer = await new Promise((resolve, reject) => {
    socket.addEventListener("open", () => socket.send(bytes));
    socket.addEventListener("message", (event) => resolve(JSON.parse(event.data)));
    socket.addEventListener("error", reject);
  });
  assert.match(answer.id, /^[a-z2-9]{10}$/);
  assert.equal(answer.id, (await (await post(bytes)).json()).id);
});

test("what is not a replay is refused, and an unknown link is a 404", async () => {
  assert.equal((await post("hello")).status, 400);
  assert.equal((await post(gzipSync(Buffer.from('{"header":{"format":2},"end":{},"ticks":[]}')))).status, 400);
  assert.equal((await fetch(`${BASE}/r/abcdefghij`)).status, 404);
  assert.equal((await fetch(`${BASE}/r/../api/health`)).status, 200, "paths are normalised before they reach the Worker");
  assert.equal((await fetch(`${BASE}/r/bad`)).status, 404);
});
