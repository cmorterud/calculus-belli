// What the relay's tests share: a `wrangler dev` of their own, which they can stop and start
// again, and a fake client.

import { spawn } from "node:child_process";
import { mkdirSync, rmSync } from "node:fs";
import assert from "node:assert/strict";

export const VERSION = "test-build";
/** The relay waits this long for a dropped player here, instead of a minute (RECONNECT_WAIT_MS). */
export const WAIT_MS = 4000;

export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** A port for a test's `wrangler dev`, or for its debugger: each gets its own, as wrangler's usual one (9229)
 *  may still be held by a relay that is stopping, and then the next never starts. The range leaves out
 *  9229 and the ports the system hands to outgoing connections. */
export const anyPort = () => 10_000 + Math.floor(Math.random() * 20_000);

export class Relay {
  /** With `port`, a relay that is running already. `opened` is how many matches an address may open in a
   *  minute and in an hour (null for the site's own limits), and `vars` more settings, each "NAME:value".
   *  `entry` is the Worker to run instead of the relay's own. */
  constructor(port, opened = 1000, vars = [], entry = undefined) {
    this.entry = entry;
    this.vars = vars;
    this.opened = opened;
    this.own = !port;
    this.port = port || anyPort();
    this.base = `http://127.0.0.1:${this.port}`;
    // What an earlier run stored, if it happened on the same port.
    if (this.own) rmSync(`.wrangler/test-${this.port}`, { recursive: true, force: true });
  }

  async start() {
    if (!this.own) return;
    // The Worker serves the website's files from ../dist (wrangler.toml); the relay needs none.
    mkdirSync(new URL("../../dist", import.meta.url), { recursive: true });
    const dev = spawn("npx", ["wrangler", "dev", ...(this.entry ? [this.entry] : []), "--port", String(this.port), "--ip", "127.0.0.1", "--inspector-port", String(anyPort()), "--persist-to", `.wrangler/test-${this.port}`, "--var", `RECONNECT_WAIT_MS:${WAIT_MS}`, "--var", "COUNTDOWN_MS:300", "--var", "WATCH_BEHIND:5", ...(this.opened ? ["--var", `OPENED_PER_MINUTE:${this.opened}`, "--var", `OPENED_PER_HOUR:${this.opened}`] : []), ...this.vars.flatMap((each) => ["--var", each])], { stdio: ["ignore", "pipe", "pipe"], detached: true, env: { ...process.env, WRANGLER_SEND_METRICS: "false" } });
    this.dev = dev;
    let log = "";
    dev.stdout.on("data", (d) => (log += d));
    dev.stderr.on("data", (d) => (log += d));
    for (let i = 0; i < 120; i++) {
      try {
        const response = await fetch(`${this.base}/api/health`);
        if (response.ok) return;
      } catch {}
      await sleep(500);
    }
    throw new Error(`wrangler dev did not start:\n${log}`);
  }

  /** wrangler starts its own children, so this stops the whole process group. */
  stop(signal = "SIGTERM") {
    if (this.dev) process.kill(-this.dev.pid, signal);
    this.dev = null;
  }

  async createMatch(per_team = 1) {
    const response = await fetch(`${this.base}/api/matches`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ name: "test", settings: { seed: 7, map: "Skirmish", per_team, fog: true, version: VERSION } }),
    });
    assert.equal(response.status, 200);
    return response.json();
  }

  /** Someone watching a match, who is sent it some turns late. */
  watcher(id) {
    return this.client(id, undefined, `ws://127.0.0.1:${this.port}/api/matches/${id}/watch`);
  }

  /** A client that queues every message it receives and can wait for the next of a kind. `headers` are for one
   *  whose page is signed in. */
  client(id, token, url = `ws://127.0.0.1:${this.port}/api/matches/${id}/ws`, headers = undefined) {
    const socket = new WebSocket(url, { headers });
    const inbox = [];
    const waiters = [];
    socket.addEventListener("message", (event) => {
      if (event.data === "pong") return;
      const message = JSON.parse(event.data);
      inbox.push(message);
      for (const waiter of [...waiters]) waiter();
    });
    const opened = new Promise((resolve, reject) => {
      socket.addEventListener("open", resolve);
      socket.addEventListener("error", reject);
    });
    return {
      socket,
      inbox,
      /** `from` is for a game that pings: the first turn it lacks. */
      async hello(name, from, faction, version = VERSION) {
        await opened;
        socket.send(JSON.stringify({ t: "hello", protocol: 3, version, name, faction, token, from }));
      },
      send(message) {
        socket.send(JSON.stringify(message));
      },
      ready(ready = true) {
        socket.send(JSON.stringify({ t: "ready", ready }));
      },
      /** The next message matching, taken out of the inbox. */
      next(match, timeout = 5000) {
        return new Promise((resolve, reject) => {
          const look = () => {
            const index = inbox.findIndex(match);
            if (index >= 0) {
              waiters.splice(waiters.indexOf(look), 1);
              clearTimeout(timer);
              resolve(inbox.splice(index, 1)[0]);
            }
          };
          const timer = setTimeout(() => {
            waiters.splice(waiters.indexOf(look), 1);
            reject(new Error(`timed out; inbox: ${JSON.stringify(inbox.slice(-5))}`));
          }, timeout);
          waiters.push(look);
          look();
        });
      },
    };
  }
}
