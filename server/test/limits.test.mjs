// What keeps one visitor from filling the relay, and what the site's pages tell a browser: an
// address may open only so many matches a minute, a match's settings are small and hold only what the
// relay knows, and the Worker's pages carry the same headers as the site's files. Run with `npm test`.

import { readFileSync } from "node:fs";
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { Relay, VERSION } from "./harness.mjs";

const PER_MINUTE = 5;
const relay = new Relay(undefined, PER_MINUTE);
const good = { seed: 7, map: "Skirmish", per_team: 1, fog: true, version: VERSION };
const open = (settings, address = "192.0.2.1") => fetch(`${relay.base}/api/matches`, { method: "POST", headers: { "cf-connecting-ip": address }, body: JSON.stringify({ name: "test", settings }) });

before(() => relay.start());
after(() => relay.stop());

test("a match's settings are small, whole and only what the relay knows", async () => {
  assert.equal((await open({ ...good, map: { Custom: { toml: "x".repeat(20_000) } } })).status, 413);
  assert.equal((await open({ ...good, per_team: 1.5 })).status, 400);
  assert.equal((await open({ ...good, per_team: 5 })).status, 400);
  const made = await open({ ...good, map: { Custom: { toml: "x".repeat(8_000) } }, extra: "y".repeat(100_000) });
  assert.equal(made.status, 200);
  assert.deepEqual(Object.keys((await made.json()).settings).sort(), ["fog", "map", "per_team", "seed", "version"]);
});

test("an address opens only so many matches a minute", async () => {
  const statuses = [];
  for (let i = 0; i < PER_MINUTE + 1; i++) statuses.push((await open(good, "192.0.2.2")).status);
  assert.deepEqual(statuses, [...Array(PER_MINUTE).fill(200), 429]);
  assert.equal((await open(good, "192.0.2.3")).status, 200, "another address still can");
  // One home has a whole IPv6 network, so its addresses count as one.
  for (let i = 0; i < PER_MINUTE; i++) assert.equal((await open(good, `2001:db8:1:2::${i + 1}`)).status, 200);
  assert.equal((await open(good, "2001:db8:1:2:aaaa::9")).status, 429);
  assert.equal((await open(good, "2001:db8:1:3::1")).status, 200);
});

test("a game that hosts too often is told so on its WebSocket", async () => {
  const url = `ws://127.0.0.1:${relay.port}/api/host?settings=${encodeURIComponent(JSON.stringify(good))}`;
  for (let i = 0; i < PER_MINUTE; i++) {
    const host = relay.client(null, undefined, url);
    await host.hello("Ann");
    await host.next((m) => m.t === "welcome");
    host.socket.close();
  }
  const refused = relay.client(null, undefined, url);
  assert.match((await refused.next((m) => m.t === "error")).message, /too many matches/);
});

test("the Worker's pages carry the same headers as the site's files", async () => {
  const file = readFileSync(new URL("../../assets/web/_headers", import.meta.url), "utf8");
  const lines = file.split("\n").filter((line) => line.startsWith("  "));
  assert.equal(lines.length, 2);
  const page = await fetch(`${relay.base}/r/aaaaaaaaaa`);
  assert.equal(page.status, 404);
  for (const line of lines) {
    const [, name, value] = /^ {2}([\w-]+): (.+)$/.exec(line);
    // wrangler dev puts its own address in place of the site's.
    assert.equal(page.headers.get(name).replaceAll(relay.base, "https://calculusbelli.com"), value);
    assert.ok(line.length <= 2000, "Cloudflare reads lines of up to 2,000 characters");
  }
});
