// Accounts (src/accounts.ts, src/players.ts): signing in, and what a signed-in player's matches do to
// their history and rating. Google and Discord are pretend-sign-in.mjs. Run with `npm test`.

import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { Relay, VERSION, sleep } from "./harness.mjs";
import { pretend, SECRETS } from "./pretend-sign-in.mjs";

let bend = (claims) => claims;
const providers = await pretend(0, (claims) => bend(claims));
const relay = new Relay(undefined, 1000, ["ACCOUNTS:on", `SIGN_IN_AT:${providers.at}`, `QUICK_MATCH:${JSON.stringify({ version: VERSION, maps: ["Skirmish"] })}`, ...Object.entries(SECRETS).map(([name, value]) => `${name}:${value}`)]);
relay.vars.push(`SITE_ORIGIN:${relay.base}`);
const off = new Relay();

before(() => Promise.all([relay.start(), off.start()]));
after(() => {
  for (const each of [relay, off]) each.stop();
  providers.stop();
});

const kind = (t) => (m) => m.t === t;
const go = (address, cookie) => fetch(address, { redirect: "manual", headers: cookie ? { cookie } : {} });
const cookieOf = (response, name) => response.headers.getSetCookie().map((each) => each.split(";")[0]).find((each) => each.startsWith(`${name}=`) && !each.endsWith("="));

/** Off to Google or Discord and back again, as a browser goes: what each step answers. */
async function wayIn(who, provider = "google", from = "") {
  const out = await go(`${relay.base}/api/account/sign-in/${provider}${from}`);
  assert.equal(out.status, 302);
  const there = await go(`${out.headers.get("location")}&who=${who}`);
  return { asking: cookieOf(out, "signing-in"), back: there.headers.get("location") };
}

/** A signed-in player's cookie. */
async function signIn(who, provider) {
  const { asking, back } = await wayIn(who, provider);
  const response = await go(back, asking);
  const cookie = cookieOf(response, "account");
  assert.ok(cookie, `${response.headers.get("location")}`);
  return cookie;
}

const mine = async (cookie, more = "") => (await go(`${relay.base}/api/account${more}`, cookie)).json();
const post = (cookie, what, body = {}, origin = relay.base) => fetch(`${relay.base}/api/account/${what}`, { method: "POST", headers: { cookie, origin, "content-type": "application/json" }, body: JSON.stringify(body) });
const page = (cookie) => (cookie ? { cookie, origin: relay.base } : undefined);

/** Two who meet in Quick Match, each signed in with this cookie or (null) a guest, taken to the match's start. */
async function play(cookies, between = async () => {}) {
  const searching = [];
  for (const cookie of cookies) {
    const player = relay.client(null, undefined, `ws://127.0.0.1:${relay.port}/api/quick`, page(cookie));
    await new Promise((resolve) => player.socket.addEventListener("open", resolve));
    player.send({ t: "search" });
    player.named = await player.next(kind("name"));
    searching.push(player);
  }
  const offers = await Promise.all(searching.map((player) => player.next(kind("offer"))));
  for (const player of searching) player.send({ t: "accept" });
  const seats = await Promise.all(searching.map((player) => player.next(kind("found"))));
  const games = seats.map((seat, index) => relay.client(seat.match_id, seat.token, undefined, page(cookies[index])));
  for (const game of games) {
    await game.hello("typed", 0);
    game.token = seats[games.indexOf(game)].token;
    game.slot = (await game.next(kind("welcome"))).slot;
    game.side = game.slot === 0 ? "blue" : "red";
    game.ready();
  }
  for (const game of games) await game.next(kind("start"));
  await between(seats, games);
  return { id: seats[0].match_id, games, offers, names: searching.map((player) => player.named) };
}

const ping = (game, tick, result) => game.send({ t: "ping", id: 1, tick, out: !!result, result });

/** Plays to a win for the first of them. */
async function win(cookies) {
  const match = await play(cookies);
  for (const game of match.games) ping(game, 3, match.games[0].side);
  return match;
}

test("nobody is signed in at first, and both ways to are offered", async () => {
  assert.deepEqual(await mine(), { signed_in: false, with: ["google", "discord"] });
  assert.equal((await mine("account=" + "0".repeat(64))).signed_in, false);
});

test("signing in makes an account once, and asks for nothing but who it is", async () => {
  for (const provider of ["google", "discord"]) {
    const { asking, back } = await wayIn("ann", provider);
    const first = await go(back, asking);
    assert.equal(first.headers.get("location"), `${relay.base}/ratings/?welcome=ratings`);
    const set = first.headers.getSetCookie().find((each) => each.startsWith("account="));
    assert.match(set, /HttpOnly; SameSite=Lax/);
    const me = await mine(cookieOf(first, "account"));
    assert.match(me.name, /^[A-Z][a-z]+ [A-Z][a-z]+$/, "two words of the site's, not what Discord calls them");
    assert.deepEqual([me.rating.rating, me.rating.provisional, me.rating.matches, me.matches], [1500, true, 0, []]);

    const again = await wayIn("ann", provider, "?from=quick");
    const second = await go(again.back, again.asking);
    assert.equal(second.headers.get("location"), `${relay.base}/#quick`);
    assert.equal((await mine(cookieOf(second, "account"))).name, me.name);
  }
  assert.notEqual((await mine(await signIn("ann", "google"))).name, (await mine(await signIn("ann", "discord"))).name, "an ID at one is nobody at the other");
});

test("an answer that was not asked for signs nobody in", async () => {
  const { asking, back } = await wayIn("eve");
  const refused = async (address, cookie, why = "failed") => {
    const response = await go(address, cookie);
    assert.equal(response.headers.get("location"), `${relay.base}/ratings/?problem=${why}`);
    assert.equal(cookieOf(response, "account"), undefined);
  };
  await refused(back, undefined);
  await refused(back, (await wayIn("mallory")).asking);
  await refused(back.replace("/google", "/discord"), asking);
  await refused(back.replace(/iss=[^&]+/, "iss=https%3A%2F%2Fdiscord.com"), asking);
  await refused(back.replace(/code=[^&]+/, "code=made-up"), asking);
  await refused(back.replace(/code=[^&]+/, "error=access_denied"), asking, "cancelled");
  await refused(`${relay.base}/api/account/sign-in/facebook`, undefined);
  for (const wrong of [{ aud: "another-site" }, { nonce: "another" }, { iss: "https://example.com" }, { exp: 1 }, { sub: "" }]) {
    bend = (claims) => ({ ...claims, ...wrong });
    const way = await wayIn("eve");
    await refused(way.back, way.asking);
  }
  bend = (claims) => claims;
  // The code works once.
  const way = await wayIn("eve");
  assert.ok(cookieOf(await go(way.back, way.asking), "account"));
  await refused(way.back, way.asking);
});

test("only the site's own pages can change an account", async () => {
  const ann = await signIn("changes");
  const { name } = await mine(ann);
  for (const what of ["rename", "listed", "sign-out", "delete"]) assert.equal((await post(ann, what, { listed: false }, "https://example.com")).status, 403);
  assert.equal((await go(`${relay.base}/api/account/rename`, ann)).status, 404, "nor by a link");
  assert.deepEqual([(await mine(ann)).name, (await mine(ann)).listed], [name, true]);
  const renamed = await (await post(ann, "rename")).json();
  assert.notEqual(renamed.name, name);
  await post(ann, "listed", { listed: false });
  assert.deepEqual([(await mine(ann)).name, (await mine(ann)).listed], [renamed.name, false]);

  const elsewhere = await signIn("changes");
  const third = await signIn("changes");
  await post(ann, "sign-out");
  assert.equal((await mine(ann)).signed_in, false);
  assert.equal((await mine(elsewhere)).signed_in, true);
  await post(elsewhere, "sign-out", { everywhere: true });
  assert.equal((await mine(third)).signed_in, false);
});

test("a Quick Match between two accounts is rated, and in both histories", async () => {
  const [ann, ben] = [await signIn("rated-ann"), await signIn("rated-ben")];
  const match = await win([ann, ben]);
  assert.ok(match.offers.every((offer) => offer.rated));
  const names = [(await mine(ann)).name, (await mine(ben)).name];
  assert.deepEqual(match.names, names.map((name) => ({ t: "name", name })), "they go by their accounts' names");
  const { changes } = await match.games[0].next(kind("rated"));
  assert.deepEqual(await match.games[1].next(kind("rated")), { t: "rated", changes });
  const of = (game) => changes.find((each) => each.slot === game.slot);
  assert.ok(of(match.games[0]).after > 1600 && of(match.games[1]).after < 1400, JSON.stringify(changes));

  const [won, lost] = [await mine(ann), await mine(ben)];
  assert.equal(won.rating.rating, of(match.games[0]).after);
  assert.deepEqual([won.total, lost.total], [{ won: 1, lost: 0, draw: 0 }, { won: 0, lost: 1, draw: 0 }]);
  assert.deepEqual([won.maps, won.factions], [{ skirmish: won.total }, { garrison: won.total }]);
  const [past] = won.matches;
  assert.deepEqual([past.id, past.outcome, past.how, past.kind, past.rating], [match.id, "won", "played", "quick", { before: 1500, after: won.rating.rating }]);
  assert.deepEqual(past.others, [{ name: names[1], guest: false, computer: null, faction: "garrison", ally: false }]);
  assert.deepEqual((await mine(ann, `?before=${past.ended}`)).matches, []);
  const info = await (await fetch(`${relay.base}/api/matches/${match.id}`)).text();
  assert.ok(!info.includes("account"), "nobody else is told who has one");

  // The rematch counts as well, for whoever is signed in by then: Ben no longer is.
  match.games[0].send({ t: "rematch" });
  const { match_id } = await match.games[0].next(kind("rematch"));
  const again = match.games.map((game, index) => relay.client(match_id, game.token, undefined, page([ann, null][index])));
  for (const game of again) {
    await game.hello("typed", 0);
    await game.next(kind("welcome"));
    game.ready();
  }
  for (const game of again) await game.next(kind("start"));
  for (const game of again) ping(game, 3, "draw");
  await sleep(300);
  assert.deepEqual([(await mine(ann)).matches[0].outcome, (await mine(ann)).rating.matches, (await mine(ben)).matches.length], ["draw", 1, 1]);
});

test("whoever watches has no say in the result, and it is not in their history", async () => {
  const [ann, ben, wim] = [await signIn("watched-ann"), await signIn("watched-ben"), await signIn("watching-wim")];
  let watcher;
  const match = await play([ann, ben], async ([{ match_id }], [, second]) => {
    watcher = relay.client(match_id, undefined, `ws://127.0.0.1:${relay.port}/api/matches/${match_id}/watch`, page(wim));
    await watcher.hello("Wim", 0);
    await watcher.next(kind("start"));
    ping(watcher, 3, second.side);
  });
  for (const game of match.games) ping(game, 3, match.games[0].side);
  await match.games[0].next(kind("rated"));
  const { result } = await (await fetch(`${relay.base}/api/matches/${match.id}`)).json();
  assert.deepEqual(result, { winner: match.games[0].slot, how: "played" });
  assert.deepEqual((await mine(wim)).matches, []);
  assert.ok(!watcher.inbox.some(kind("rated")), "a watcher is minutes behind, and is not told");
});

test("a match with a guest is kept for the one with an account, and rated for nobody", async () => {
  const ann = await signIn("with-guest");
  const match = await win([ann, null]);
  assert.ok(match.offers.every((offer) => offer.rated === undefined));
  await sleep(300);
  const me = await mine(ann);
  assert.deepEqual([me.rating.matches, me.total.won, me.matches[0].rating], [0, 1, null]);
  assert.deepEqual(me.matches[0].others.map(({ name, guest }) => [name, guest]), [[match.names[1].name, true]]);
});

test("friends' matches are kept without what anyone typed, and not rated", async () => {
  const [ann, ben] = [await signIn("friend-ann"), await signIn("friend-ben")];
  const { id } = await relay.createMatch();
  const games = [ann, ben].map((cookie) => relay.client(id, undefined, undefined, page(cookie)));
  for (const game of games) {
    await game.hello("Typed Name", 0);
    await game.next(kind("welcome"));
    game.ready();
  }
  for (const game of games) await game.next(kind("start"));
  for (const game of games) ping(game, 3, "red");
  await sleep(300);
  const [lost, won] = [await mine(ann), await mine(ben)];
  assert.deepEqual([lost.matches[0].outcome, won.matches[0].outcome, won.matches[0].kind, won.rating.matches], ["lost", "won", "friends", 0]);
  assert.ok(!JSON.stringify(won).includes("Typed"));
});

test("nobody signs in once they are winning, or writes who they are themselves", async () => {
  const [late, victim] = [await signIn("late"), await signIn("victim")];
  const { id } = await relay.createMatch();
  const { name } = await mine(victim);
  const first = relay.client(id, undefined, undefined, { "x-account": JSON.stringify({ id: "anything", name }) });
  await first.hello("A", 0);
  const { token } = await first.next(kind("welcome"));
  // Another site's page, which a browser would not send the cookie for anyway.
  const second = relay.client(id, undefined, undefined, { cookie: victim, origin: "https://example.com" });
  await second.hello("B", 0);
  await second.next(kind("welcome"));
  for (const game of [first, second]) game.ready();
  for (const game of [first, second]) await game.next(kind("start"));
  const again = relay.client(id, token, undefined, page(late));
  await again.hello("A", 0);
  await again.next(kind("start"));
  for (const game of [again, second]) ping(game, 3, "blue");
  await sleep(300);
  for (const cookie of [late, victim]) assert.deepEqual((await mine(cookie)).matches, []);
});

test("games that disagree settle nothing", async () => {
  const [ann, ben] = [await signIn("honest"), await signIn("liar")];
  const match = await play([ann, ben]);
  const [honest, liar] = match.games;
  ping(liar, 2, liar.side);
  ping(honest, 3);
  ping(honest, 9, honest.side);
  ping(liar, 9, honest.side);
  await sleep(300);
  assert.deepEqual((await mine(ann)).matches, [], "not before both have gone");
  for (const game of match.games) game.send({ t: "leave" });
  await sleep(500);
  const me = await mine(ann);
  assert.deepEqual([me.matches[0].how, me.matches[0].outcome, me.rating.matches, me.total.won], ["disputed", "none", 0, 0]);
});

test("the same two are rated five times a day, and then are on the public list", async () => {
  const [ann, ben] = [await signIn("often-ann"), await signIn("often-ben")];
  const list = async () => (await (await fetch(`${relay.base}/api/ratings`)).json()).players;
  const { name } = await mine(ann);
  for (let i = 0; i < 6; i++) {
    if (i === 4) assert.ok(!(await list()).some((each) => each.name === name), "not before its fifth match");
    await win([ann, ben]);
    await sleep(200);
  }
  await sleep(1100);
  const [me, other] = [await mine(ann), await mine(ben)];
  assert.deepEqual([me.matches.length, me.rating.matches, me.matches[0].rating], [6, 5, null]);
  const listed = (await list()).filter((each) => [me.name, other.name].includes(each.name));
  assert.deepEqual(listed.map(({ name, rating, won, lost }) => [name, rating, won, lost]), [[me.name, me.rating.rating, 5, 0], [other.name, other.rating.rating, 0, 5]]);
  await post(ben, "listed", { listed: false });
  await sleep(1100);
  assert.ok(!(await list()).some((each) => each.name === other.name));

  // One of them deletes their account: it goes from the other's history too, and the match with it from nobody's.
  const file = await go(`${relay.base}/api/account/data`, ann);
  assert.match(file.headers.get("content-disposition"), /attachment/);
  assert.equal((await file.json()).matches.length, 6);
  assert.equal((await post(ann, "delete")).status, 200);
  assert.equal((await mine(ann)).signed_in, false);
  const after = await mine(ben);
  assert.deepEqual([after.matches.length, after.matches[0].others[0].name, after.matches[0].others[0].guest, after.rating.rating], [6, null, true, other.rating.rating]);
  await sleep(1100);
  assert.ok(!(await list()).some((each) => each.name === me.name));
  assert.notEqual((await mine(await signIn("often-ann"))).name, me.name, "signing in again starts afresh");
});

test("while accounts are off there are none", async () => {
  for (const path of ["account", "account/sign-in/google", "account/back/google", "ratings"]) assert.equal((await go(`${off.base}/api/${path}`)).status, 404);
});
