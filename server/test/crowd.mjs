// A crowd on a relay of its own, on this machine: many online matches at once, half of them found through
// Quick Match, beside people who only visit or play the AI. It checks that every match gets its turns
// and its orders on time, and says what the crowd costs of Cloudflare's daily allowances.
//
//   node test/crowd.mjs --matches 100 --visitors 500 --seconds 120 [--orders 0.75] [--watchers 0]
//
// `--watchers` is how many people watch each of the friends' matches (src/watch.ts).
// `--orders` is how many orders a second each player gives. It is not part of `npm test`, and it never
// goes to the live site: that would use up the site's own allowance and count as players.

import { Relay, VERSION, sleep } from "./harness.mjs";

const option = (name, otherwise) => {
  const at = process.argv.indexOf(`--${name}`);
  return at < 0 ? otherwise : Number(process.argv[at + 1]);
};
const MATCHES = option("matches", 100);
const VISITORS = option("visitors", 5 * MATCHES);
const SECONDS = option("seconds", 120);
const ORDERS = option("orders", 0.75);
const WATCHERS = option("watchers", 0);
const [WATCH_PING, WATCH_PONG] = ["ping", "pong"].map((t) => `{"t":"${t}","id":4294967295}`); // src/protocol.ts
const watching = { started: 0, sent: 0, bytes: 0 };

const pool = { version: VERSION, maps: ["Skirmish"] };
const relay = new Relay(undefined, 1000, [`QUICK_MATCH:${JSON.stringify(pool)}`], "test/metered.ts");
const address = (n) => `198.${18 + (n >> 16)}.${(n >> 8) & 255}.${n & 255}`;
const trouble = new Map();
const wrong = (what) => trouble.set(what, (trouble.get(what) ?? 0) + 1);
const gaps = [];
const trips = [];
const at = (sorted, share) => sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * share))] ?? 0;
const spread = (all) => {
  all.sort((a, b) => a - b);
  return `half within ${Math.round(at(all, 0.5))} ms, 99% within ${Math.round(at(all, 0.99))} ms, the worst ${Math.round(at(all, 1))} ms`;
};

function socket(path, from, heard) {
  const made = new WebSocket(`ws://127.0.0.1:${relay.port}${path}`, { headers: { "cf-connecting-ip": from } });
  made.addEventListener("message", (event) => heard(JSON.parse(event.data), made));
  made.addEventListener("error", () => wrong("a connection failed"));
  return made;
}
const say = (to, message) => to.readyState === WebSocket.OPEN && to.send(JSON.stringify(message));

/** Plays in a match as the game does: a ping a second, a checksum every 100 ticks, and orders. */
function play(id, token, from) {
  const player = { started: 0, turns: 0 };
  let next = 0;
  let last = 0;
  let seq = 0;
  const given = new Map();
  const timers = [];
  let slot = null;
  const line = socket(`/api/matches/${id}/ws`, from, (message) => {
    if (message.t === "error" || message.t === "desync" || message.t === "ended" || message.t === "paused") wrong(`${message.t}: ${message.message ?? message.reason ?? JSON.stringify(message.waiting ?? "")}`.slice(0, 90));
    if (message.t === "welcome") {
      slot = message.slot;
      say(line, { t: "ready", ready: true });
    }
    if (message.t === "start") {
      player.started = Date.now();
      const order = () => {
        given.set(seq, performance.now());
        say(line, { t: "orders", seq, commands: [{ Move: { units: [1, 2, 3, 4, 5], target: { x: 1234567, y: 7654321 }, n: seq } }] });
        seq += 1;
        timers.push(setTimeout(order, (-Math.log(1 - Math.random()) * 1000) / ORDERS));
      };
      if (ORDERS > 0) timers.push(setTimeout(order, 1000 * Math.random()));
    }
    if (message.t !== "turn") return;
    const now = performance.now();
    if (message.turn !== next) wrong("a turn was missed");
    next = message.turn + 1;
    player.turns += 1;
    if (last) gaps.push(now - last);
    last = now;
    for (const each of message.commands) {
      if (each.player !== slot) continue;
      trips.push(now - given.get(each.command.Move.n));
      given.delete(each.command.Move.n);
    }
    if (message.turn % 100 === 0) say(line, { t: "hash", tick: message.turn, checksum: String(message.turn), round: 0 });
  });
  line.addEventListener("open", () => say(line, { t: "hello", protocol: 3, version: VERSION, name: "crowd", token, from: 0 }));
  let pings = 0;
  timers.push(setInterval(() => say(line, { t: "ping", id: ++pings, tick: next }), 1000));
  player.stop = () => {
    timers.forEach(clearTimeout);
    if ([...given.values()].some((when) => performance.now() - when > 2000)) wrong("an order never came back");
    say(line, { t: "leave" });
  };
  return player;
}

/** Watches a match as the game does: its turns come in order, and none is missed. */
function watch(id, from) {
  let next = 0;
  const line = new WebSocket(`ws://127.0.0.1:${relay.port}/api/matches/${id}/watch`, { headers: { "cf-connecting-ip": from } });
  line.addEventListener("open", () => say(line, { t: "hello", protocol: 3, version: VERSION, name: "", from: 0 }));
  line.addEventListener("error", () => wrong("a watcher's connection failed"));
  line.addEventListener("message", ({ data }) => {
    if (data === WATCH_PONG) return;
    watching.sent += 1;
    watching.bytes += data.length;
    const message = JSON.parse(data);
    if (message.t === "start") watching.started += 1;
    if (message.t === "error") wrong(`a watcher was told ${message.message}`);
    if (message.t !== "catchup") return;
    if (message.next_turn < next || message.turns.some(({ turn }) => turn < next || turn >= message.next_turn)) wrong("a watcher's turns came twice or out of order");
    next = message.next_turn;
  });
  setInterval(() => line.readyState === WebSocket.OPEN && line.send(WATCH_PING), 3000);
}

/** Searches as the Quick Match page does, accepts, and plays the match it is given. */
function search(from) {
  return new Promise((resolve) => {
    const line = socket("/api/quick", from, (message) => {
      if (message.t === "offer") say(line, { t: "accept" });
      if (message.t === "stopped") wrong(`Quick Match stopped: ${message.message}`);
      if (message.t === "found") resolve(play(message.match_id, message.token, from));
    });
    line.addEventListener("open", () => say(line, { t: "search" }));
  });
}

const call = async (path, from, body) => {
  const response = await fetch(`${relay.base}${path}`, { method: body ? "POST" : "GET", headers: { "cf-connecting-ip": from }, body: body && JSON.stringify(body) }).catch(() => null);
  if (!response?.ok) wrong(`${path} answered ${response?.status ?? "nothing"}`);
  return response?.json();
};

/** Someone who opens the home page and starts a match against the AI: half an hour's requests, at once. */
async function visit(n) {
  const from = address(100_000 + n);
  const sent = (...events) => call("/api/counts", from, { events: events.map(([event, detail = ""]) => ({ event, mode: event === "visit" ? "" : "ai", nth: event === "visit" ? 0 : 1, detail })) });
  await sleep(Math.random() * SECONDS * 900);
  await call("/api/world", from);
  await sent(["visit"], ["play"]);
  await sent(["now", "arrived"], ["start"], ["drawn", "3-5"]);
  const match = `l:crowd${String(n).padStart(8, "0")}`;
  await sent(["order"], ["structure"], ["minute", "1"]);
  for (let five = 1; five <= 6; five++) {
    await sent(["now", "orders"], ["minute", "5"], ["active", "5"]);
    await call("/api/world/report", from, { match, tick: 3000 * five, totals: { built: 40 * five, destroyed: 25 * five, commanders: 0, missiles: 0 } });
  }
}

try {
  await relay.start();
  const began = Date.now();
  const friends = Array.from({ length: Math.ceil(MATCHES / 2) }, async (_, n) => {
    await sleep(Math.random() * 10_000);
    const from = address(n);
    const made = await call("/api/matches", from, { name: "crowd", settings: { seed: n, map: "Skirmish", per_team: 1, fog: true, version: VERSION } });
    for (let each = 0; made?.id && each < WATCHERS; each++) setTimeout(watch, Math.random() * 8000, made.id, address(30_000 + WATCHERS * n + each));
    return made?.id ? [play(made.id, undefined, from), play(made.id, undefined, address(10_000 + n))] : [];
  });
  const strangers = Array.from({ length: 2 * Math.floor(MATCHES / 2) }, async (_, n) => {
    await sleep(Math.random() * 10_000);
    return search(address(20_000 + n));
  });
  const visitors = Array.from({ length: VISITORS }, (_, n) => visit(n));
  // What a match costs as it goes on is counted once all have started, which costs more.
  await sleep(15_000);
  const before = await call("/api/meter", address(0));
  const since = Date.now();
  await sleep(SECONDS * 1000 - 15_000);
  const settled = (each) => Promise.race([each, sleep(1000).then(() => [])]);
  const players = (await Promise.all([...friends, ...strangers].map(settled))).flat();
  const playing = players.filter((each) => each.started);
  const used = await call("/api/meter", address(0));
  const counted = Date.now();
  const turns = playing.reduce((all, each) => all + each.turns, 0);
  const due = playing.reduce((all, each) => all + (Date.now() - each.started) / 100, 0);
  players.forEach((each) => each.stop());
  await Promise.race([Promise.all(visitors), sleep(20_000)]);

  console.log(`${playing.length} of ${2 * MATCHES} players were in a match, for ${Math.round((Date.now() - began) / 1000)} s; ${VISITORS} visitors.`);
  console.log(`Turns: ${((100 * turns) / due).toFixed(1)}% of those due. Between two: ${spread(gaps)}.`);
  console.log(`An order and back: ${spread(trips)}.`);
  if (WATCHERS > 0) console.log(`Watchers: ${watching.started} of ${WATCHERS * friends.length} saw a match, sent ${watching.sent} messages and ${Math.round(watching.bytes / 1000)} kB in all.`);
  const halfHours = (playing.length / 2) * ((counted - since) / 1_800_000) || 1;
  const each = (what) => Math.round(((used[what] ?? 0) - (before[what] ?? 0)) / halfHours);
  console.log(`What it cost:`, used);
  console.log(`For each half-hour match: ${each("Match rows")} rows, ${each("Match messages")} messages.`);
  if (trouble.size > 0) {
    console.log("Went wrong:", Object.fromEntries(trouble));
    process.exitCode = 1;
  }
} finally {
  relay.stop();
}
process.exit();
