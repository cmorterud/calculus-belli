// Shared replays: a replay from the replay vault (src/replay_vault.rs) uploaded to R2 under a
// short id made from its bytes, and its page, which link previews read and which plays it.
//
//   POST /api/replays            the replay file's bytes (gzip'd JSON, at most 2 MB)  ->  { id, url }
//   GET  /api/replays/upload     the same as one binary message on a WebSocket, for the desktop
//                                game, which has a WebSocket client and no HTTP one
//   GET  /r/:id                  the replay's page: a title, picture and description for link
//                                previews, the match's facts, and Watch, which plays it here
//   GET  /r/:id/preview.png      its picture: the match as a battle plan (src/plan.ts, src/press.ts)
//   GET  /r/:id/replay.simreplay the file, which the game fetches (?replay=/r/:id/replay.simreplay)
//
// The bucket is bound as REPLAYS (wrangler.toml). Where it is not (a deploy before the bucket
// was made), sharing answers 503 and says so.

import { SECURITY_HEADERS } from "./headers";
import { MOST_PLAYERS } from "./protocol";

/** Visitor counts (GoatCounter: no cookies, no personal data), the same as data/site.toml's
 *  `counter`, which the rest of the site's pages carry. */
export const COUNTER_TAG = `<script data-goatcounter="https://calculusbelli.goatcounter.com/count" async src="https://gc.zgo.at/count.js"></script>`;

/** The player counts, which come first (assets/web/player-counts.js). */
export const COUNTS_TAG = `<script src="/player-counts.js" data-counts="on"></script>`;
/** The line at the foot, the same as src/site.rs's `footer`. */
export const FOOTER = `<footer class="sitefoot"><a href="/privacy/">Privacy</a><a href="mailto:contact@calculusbelli.com">Contact</a></footer>`;

/** The replay file's largest size, gzip'd. A 30-minute 4v4 is about 52 KB. */
export const MAX_REPLAY_BYTES = 2 * 1024 * 1024;
/** Its largest size unpacked. */
const MAX_JSON_BYTES = 40 * 1024 * 1024;
/** Shares from one address an hour (counted at each Cloudflare location, so roughly). */
const SHARES_PER_HOUR = 30;
/** The replay file format this server understands (crates/sim-core/src/replay.rs, FORMAT). */
const FORMAT = 1;
/** The maps with a picture in the site's maps/ folder, and their widths in world units
 *  (src/site.rs has a test that compares them with the game's). */
const MAPS = new Map([
  ["skirmish", 10240],
  ["highland", 10240],
  ["twin_passes", 20480],
  ["saddleback", 10240],
  ["stillwater", 10240],
  ["scattered_isles", 20480],
  ["caldera", 10240],
  ["sunken_road", 15360],
  ["lantern_atoll", 20480],
  ["whetstone", 5120],
  ["dovetail", 10240],
  ["hoarfrost_sound", 15360],
  ["saltreach", 20480],
]);
/** The factions' names, by their number in a replay (data/factions.toml; the same test). */
export const FACTIONS = ["Garrison Corps", "Breakers' Union", "Survey Directorate"];

export interface ReplayEnv {
  REPLAYS?: R2Bucket;
  /** The website's files. */
  ASSETS?: Fetcher;
  PRESS: DurableObjectNamespace<import("./press").ReplayPress>;
}

export type Team = "Blue" | "Red";
type MapRef = "Skirmish" | "Playtest" | { Bundled: { name: string } } | { Generated: { choices: { kind?: string } } } | { Custom: unknown } | { Campaign: { id: string } } | { Scenario: { id: string } };

/** What the page shows, kept as the object's metadata so that the page never reads the file. */
export interface ReplayFacts {
  map: string;
  picture: string;
  /** The map's width in world units, where this server knows the map. */
  size: number | null;
  /** Whether it has a picture of its own, /r/:id/preview.png. */
  drawn: boolean;
  /** The unit data's hash, in hex: a site with other unit data no longer plays it. */
  units: string;
  per_team: number;
  players: { name: string; team: Team; faction: string }[];
  ticks: number;
  winner: Team | "Draw" | null;
  game_version: string;
  seed: number;
}

const CORS = { "access-control-allow-origin": "*" };

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json", ...CORS } });
}

/** POST /api/replays, or the WebSocket at /api/replays/upload. */
export async function shareRoute(request: Request, env: ReplayEnv, ctx: ExecutionContext, origin: string, siteName: string): Promise<Response> {
  const from = request.headers.get("cf-connecting-ip") ?? "local";
  if (request.headers.get("upgrade") === "websocket") {
    const [client, server] = Object.values(new WebSocketPair());
    server.accept();
    server.addEventListener("message", async (event) => {
      const data = event.data;
      const bytes = typeof data === "string" ? new TextEncoder().encode(data) : new Uint8Array(data as ArrayBuffer);
      const answer = await share(bytes, env, ctx, from, origin, siteName);
      server.send(JSON.stringify(answer.body));
      server.close(1000, "done");
    });
    return new Response(null, { status: 101, webSocket: client });
  }
  if (request.method !== "POST") return json({ error: "POST the replay file" }, 405);
  const length = Number(request.headers.get("content-length") ?? 0);
  if (length > MAX_REPLAY_BYTES) return json({ error: "that replay is too large to share" }, 413);
  const bytes = new Uint8Array(await request.arrayBuffer());
  const answer = await share(bytes, env, ctx, from, origin, siteName);
  return json(answer.body, answer.status);
}

/** Checks a replay, keeps it, and gives its link. */
export async function share(bytes: Uint8Array, env: ReplayEnv, ctx: ExecutionContext, from: string, origin: string, siteName: string): Promise<{ status: number; body: object }> {
  if (!env.REPLAYS) return { status: 503, body: { error: "sharing replays is not set up on this server yet" } };
  if (bytes.length > MAX_REPLAY_BYTES) return { status: 413, body: { error: "that replay is too large to share" } };
  const id = await idFor(bytes);
  const address = `${origin}/r/${id}`;
  const key = `r/${id}.simreplay`;
  // The same replay shared again is the same link, and costs nothing.
  if (!(await env.REPLAYS.head(key))) {
    if (!(await allowed(from, ctx, origin))) return { status: 429, body: { error: "too many replays shared from here in the last hour; try again later" } };
    const pressed = await env.PRESS.get(env.PRESS.idFromName(id)).press(bytes, address, siteName);
    if ("error" in pressed) return { status: 400, body: { error: `not a replay this server can read: ${pressed.error}` } };
    // The picture first: the replay's page is there once the replay is.
    if (pressed.picture) await env.REPLAYS.put(`r/${id}.png`, pressed.picture, { httpMetadata: { contentType: "image/png" } });
    await env.REPLAYS.put(key, bytes, { httpMetadata: { contentType: "application/octet-stream" }, customMetadata: { facts: JSON.stringify(pressed.facts) } });
  }
  return { status: 200, body: { id, url: address } };
}

/** A replay's id: its bytes' SHA-256, as the first 10 letters of base 32. */
export async function idFor(bytes: Uint8Array): Promise<string> {
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
  const alphabet = "abcdefghijkmnpqrstuvwxyz23456789";
  let id = "";
  for (let i = 0; id.length < 10; i++) id += alphabet[digest[i] % 32];
  return id;
}

/** Counts a share against the address's hour, in this location's cache. */
async function allowed(from: string, ctx: ExecutionContext, origin: string): Promise<boolean> {
  const cache = (caches as unknown as { default: Cache }).default;
  const hour = Math.floor(Date.now() / 3_600_000);
  const key = new Request(`${origin}/__share-count/${encodeURIComponent(from)}/${hour}`);
  const hit = await cache.match(key);
  const count = hit ? Number(await hit.text()) : 0;
  if (count >= SHARES_PER_HOUR) return false;
  ctx.waitUntil(cache.put(key, new Response(String(count + 1), { headers: { "cache-control": "max-age=3600" } })));
  return true;
}

/** The replay's JSON: gzip'd, or plain, as the game reads both. */
export async function readReplay(bytes: Uint8Array): Promise<{ header: Record<string, unknown>; end: Record<string, unknown>; ticks: unknown[]; units: string }> {
  let text: string;
  if (bytes[0] === 0x1f && bytes[1] === 0x8b) {
    const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip"));
    const reader = stream.getReader();
    const parts: Uint8Array[] = [];
    let total = 0;
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      total += value.length;
      if (total > MAX_JSON_BYTES) throw new Error("it unpacks too large");
      parts.push(value);
    }
    text = new TextDecoder().decode(await new Blob(parts).arrayBuffer());
  } else {
    text = new TextDecoder().decode(bytes);
  }
  const replay = JSON.parse(text);
  if (typeof replay !== "object" || !replay?.header || !replay?.end || !Array.isArray(replay.ticks)) throw new Error("it has no header, end or ticks");
  if (replay.header.format !== FORMAT) throw new Error(`it is format ${replay.header.format}, and this server reads format ${FORMAT}`);
  // The unit data's hash is a 64-bit number, whose last digits JSON.parse would lose.
  const units = /"units_hash"\s*:\s*(\d{1,20})\b/.exec(text.slice(0, 200_000))?.[1];
  return { ...replay, units: units ? BigInt(units).toString(16).padStart(16, "0") : "" };
}

export const titleCase = (name: string) => name.split("_").map((word) => word.charAt(0).toUpperCase() + word.slice(1)).join(" ");

/** A map's name, its picture and its width, if the site has one. */
export function mapFacts(map: MapRef): { name: string; picture: string; size: number | null } {
  let name = "Custom map";
  let picture = "social-preview.png";
  let size: number | null = null;
  if (map === "Skirmish") [name, picture, size] = ["Skirmish", "maps/skirmish.png", MAPS.get("skirmish") ?? null];
  else if (map === "Playtest") name = "Playtest";
  else if (typeof map !== "object" || map === null) throw new Error("it names no map");
  else if ("Bundled" in map) {
    name = titleCase(String(map.Bundled.name));
    size = MAPS.get(map.Bundled.name) ?? null;
    if (size) picture = `maps/${map.Bundled.name}.png`;
  } else if ("Generated" in map) [name, picture] = [`Generated ${titleCase(String(map.Generated.choices?.kind ?? "map"))}`, "maps/generate.png"];
  else if ("Campaign" in map) name = titleCase(String(map.Campaign.id));
  else if ("Scenario" in map) name = titleCase(String(map.Scenario.id));
  return { name: name.slice(0, 48), picture, size };
}

/** What the page shows, from the replay. */
export function factsOf(replay: { header: Record<string, unknown>; end: Record<string, unknown>; units: string }): ReplayFacts {
  const header = replay.header;
  const { name, picture, size } = mapFacts(header.map as MapRef);
  const players = (Array.isArray(header.players) ? header.players : []).slice(0, MOST_PLAYERS).map((player: { name?: unknown; team?: unknown; faction?: unknown }) => ({
    name: String(player.name ?? "").slice(0, 32),
    team: (player.team === "Red" ? "Red" : "Blue") as Team,
    faction: FACTIONS[Number(player.faction ?? 0)] ?? "",
  }));
  const result = replay.end.result as { Winner?: Team } | "Draw" | null | undefined;
  const winner = result === "Draw" ? "Draw" : result?.Winner === "Blue" || result?.Winner === "Red" ? result.Winner : null;
  return {
    map: name,
    picture,
    size,
    drawn: false,
    units: replay.units,
    per_team: Math.max(1, Math.min(MOST_PLAYERS / 2, Number(header.per_team) || 1)),
    players,
    ticks: Math.max(0, Number(replay.end.tick) || 0),
    winner,
    game_version: String(header.game_version ?? "").slice(0, 24),
    seed: Number(header.seed) || 0,
  };
}

/** GET /r/:id, /r/:id/preview.png and /r/:id/replay.simreplay. */
export async function replayPage(parts: string[], env: ReplayEnv, origin: string, siteName: string, ratings: boolean): Promise<Response> {
  const id = parts[1] ?? "";
  if (!/^[a-z2-9]{10}$/.test(id) || parts.length > 3 || (parts.length === 3 && parts[2] !== "replay.simreplay" && parts[2] !== "preview.png")) return notFound(siteName, ratings);
  if (!env.REPLAYS) return notFound(siteName, ratings);
  const key = `r/${id}.simreplay`;
  if (parts[2] === "preview.png") {
    const object = await env.REPLAYS.get(`r/${id}.png`);
    if (!object) return notFound(siteName, ratings);
    return new Response(object.body, { headers: { "content-type": "image/png", "x-content-type-options": "nosniff", "cache-control": "public, max-age=31536000, immutable" } });
  }
  if (parts.length === 3) {
    const object = await env.REPLAYS.get(key);
    if (!object) return notFound(siteName, ratings);
    return new Response(object.body, {
      headers: { "content-type": "application/octet-stream", "content-disposition": `attachment; filename="${id}.simreplay"`, "x-content-type-options": "nosniff", "cache-control": "public, max-age=31536000, immutable", ...CORS },
    });
  }
  const object = await env.REPLAYS.head(key);
  if (!object) return notFound(siteName, ratings);
  let facts: ReplayFacts;
  try {
    facts = JSON.parse(object.customMetadata?.facts ?? "");
  } catch {
    return notFound(siteName, ratings);
  }
  // With other unit data a replay would play out another way, so the game refuses it, and the page
  // says so first.
  const units = await unitsNow(env.ASSETS, origin);
  const stale = Boolean(units && facts.units && units !== facts.units);
  return new Response(page(id, facts, origin, siteName, stale, ratings), { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "public, max-age=300", ...SECURITY_HEADERS } });
}

/** The unit data the site's game plays now (examples/site.rs writes it), if it says. */
export async function unitsNow(assets: Fetcher | undefined, origin: string): Promise<string | undefined> {
  const now = await assets?.fetch(`${origin}/units-hash.txt`).then((response) => (response.ok ? response.text() : ""), () => "");
  return /^[0-9a-f]{16}$/.exec(now?.trim() ?? "")?.[0];
}

export const escape = (text: string) => text.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c] as string);

/** How long the match took, as m:ss or h:mm:ss. */
export function matchLength(ticks: number): string {
  const seconds = Math.floor(ticks / 10);
  const two = (n: number) => String(n).padStart(2, "0");
  return seconds >= 3600 ? `${Math.floor(seconds / 3600)}:${two(Math.floor(seconds / 60) % 60)}:${two(seconds % 60)}` : `${Math.floor(seconds / 60)}:${two(seconds % 60)}`;
}

/** The page's title, as a link preview shows it. */
export function titleOf(facts: ReplayFacts): string {
  const side = (team: Team) => facts.players.filter((player) => player.team === team).map((player) => player.name).join(" & ") || team;
  const sides = `${side("Blue")} vs ${side("Red")}`;
  const outcome = facts.winner === "Draw" ? "a draw" : facts.winner ? `${side(facts.winner)} won` : "unfinished";
  return `${facts.map} ${facts.per_team}v${facts.per_team}: ${sides}, ${outcome} (${matchLength(facts.ticks)})`;
}

function page(id: string, facts: ReplayFacts, origin: string, siteName: string, stale: boolean, ratings: boolean): string {
  const title = titleOf(facts);
  const description = stale
    ? `A ${matchLength(facts.ticks)} match on ${facts.map}, from before the units last changed.`
    : `Watch this ${matchLength(facts.ticks)} match replayed in your browser: ${siteName} simulates every shot, so a replay is just the orders, played again.`;
  const address = `${origin}/r/${id}`;
  // Its own picture is a wide one; without, the map's is a small square.
  const picture = facts.drawn ? `${address}/preview.png` : `${origin}/${facts.picture}`;
  const wide = facts.drawn || facts.picture === "social-preview.png";
  const card = wide ? "summary_large_image" : "summary";
  const described = facts.drawn ? `The match as a battle plan: each side's structures and movements over the map, ${facts.map}` : `The map, ${facts.map}`;
  const watch = `/?replay=${encodeURIComponent(`/r/${id}/replay.simreplay`)}`;
  const team = (which: Team) =>
    facts.players
      .filter((player) => player.team === which)
      .map((player) => `<li>${escape(player.name)}${player.faction ? ` <small>${escape(player.faction)}</small>` : ""}</li>`)
      .join("");
  const outcome = facts.winner === "Draw" ? "Draw" : facts.winner ? `${facts.winner} won` : "Unfinished";
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escape(title)} · ${escape(siteName)}</title>
<meta name="description" content="${escape(description)}">
<link rel="canonical" href="${escape(address)}">
<meta name="robots" content="noindex">
<meta property="og:type" content="video.other">
<meta property="og:site_name" content="${escape(siteName)}">
<meta property="og:url" content="${escape(address)}">
<meta property="og:title" content="${escape(title)}">
<meta property="og:description" content="${escape(description)}">
<meta property="og:image" content="${escape(picture)}">
${wide ? `<meta property="og:image:width" content="1200">\n<meta property="og:image:height" content="630">\n` : ""}<meta property="og:image:alt" content="${escape(described)}">
<meta name="twitter:card" content="${card}">
<meta name="twitter:title" content="${escape(title)}">
<meta name="twitter:description" content="${escape(description)}">
<meta name="twitter:image" content="${escape(picture)}">
<meta name="twitter:image:alt" content="${escape(described)}">
<link rel="icon" href="/thumbnail.png">
${SHARED_STYLE}
${COUNTS_TAG}
${CARD_STYLE}
</head>
<body>
${header(siteName, ratings)}
<main>
  <div class="card${facts.drawn ? " drawn" : ""}">
    ${facts.drawn ? `<img src="/r/${id}/preview.png" width="1200" height="630" alt="${escape(described)}">` : `<img src="/${escape(facts.picture)}" alt="${escape(described)}">`}
    <div>
      <h1>${escape(facts.map)} ${facts.per_team}v${facts.per_team}</h1>
      <p class="facts">${escape(outcome)} &middot; ${matchLength(facts.ticks)} &middot; seed ${facts.seed} &middot; game version ${escape(facts.game_version)}</p>
      <div class="sides">
        <div class="blue"><h2>Blue</h2><ul>${team("Blue")}</ul></div>
        <div class="red"><h2>Red</h2><ul>${team("Red")}</ul></div>
      </div>
      ${stale ? `<p class="stale">The units have changed since this match was played, so it would no longer play out the same and the game cannot show it.</p>` : ""}
      <div class="actions">
        ${stale ? `<a class="button primary" href="/#play">Play a match</a>` : `<a class="button primary" href="${escape(watch)}">Watch</a>`}
        <a class="button ghost" href="/r/${id}/replay.simreplay" download>Download</a>
      </div>
    </div>
  </div>
  <p class="hint">A replay is the match's orders, played through the simulation again. After an update to the game it may play out differently from the match above, or no longer play. In the match, <kbd>V</kbd> switches whose sight, and <kbd>-</kbd> and <kbd>=</kbd> the speed.</p>
</main>
${FOOTER}
${COUNTER_TAG}
</body>
</html>`;
}

/** How a match's page looks: its picture, its facts, and its buttons, on a card. */
export const CARD_STYLE = `<style>
  body { margin: 0; background: var(--bg); color: var(--text); font-size: 16px; line-height: 1.5; }
  a { color: var(--brass-strong); }
  :focus-visible { outline: 2px solid var(--brass-strong); outline-offset: 2px; }
  main { max-width: 760px; margin: 0 auto; padding: 48px 24px 72px; }
  .card { display: grid; grid-template-columns: 200px 1fr; gap: 24px; padding: 22px; background: var(--panel); border-radius: var(--radius); }
  .card.drawn { display: block; padding: 0; overflow: hidden; }
  .card.drawn > div { padding: 22px 26px 26px; }
  .card img { width: 200px; height: 200px; object-fit: cover; image-rendering: pixelated; border-radius: 8px; background: #1b2418; }
  .card.drawn img { display: block; width: 100%; height: auto; image-rendering: auto; border-radius: 0; }
  .stale { margin: 0 0 16px; padding: 10px 14px; border-left: 3px solid var(--brass); background: var(--panel-raised); color: var(--text-strong); }
  h1 { margin: 0 0 6px; font-size: 32px; line-height: 1.15; font-weight: 600; color: var(--text-strong); }
  .facts { color: var(--muted); font-size: 14.5px; margin: 0 0 14px; }
  .sides { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; margin: 0 0 18px; }
  .sides h2 { margin: 0 0 4px; font-size: 14px; font-weight: 600; }
  .sides ul { margin: 0; padding: 0; list-style: none; color: var(--text-strong); }
  .sides small { color: var(--muted); }
  .blue h2 { color: var(--blue); } .red h2 { color: var(--red); }
  .actions { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }
  .button { display: inline-block; padding: 12px 26px; border-radius: 9px; font-weight: 600; text-decoration: none; }
  .primary { background: var(--brass); color: var(--brass-ink); }
  .primary:hover { background: var(--brass-strong); }
  .ghost { border: 1px solid var(--line); color: var(--text-strong); }
  .hint { color: var(--muted); font-size: 13px; margin-top: 16px; }
  kbd { font: 12px ui-monospace, monospace; color: var(--text-strong); border: 1px solid var(--line); border-bottom-width: 2px; border-radius: 4px; padding: 1px 5px; }
  @media (max-width: 560px) { .card { grid-template-columns: 1fr; } .card:not(.drawn) img { width: 100%; height: auto; aspect-ratio: 1; } }
</style>`;

/** The colors, lettering and header every page of the site shares (assets/web/site.css). */
export const SHARED_STYLE = `<link rel="stylesheet" href="/site.css">`;

/** The bar along the top, the same as the landing page's (index.html). */
export function header(siteName: string, ratings: boolean): string {
  return `<header class="sitebar"><div>
<a class="brand" href="/"><img src="/thumbnail.png" alt="" width="30" height="30">${escape(siteName)}</a>
<nav id="site-nav" aria-label="Main" popover><a href="/?tutorial">Tutorial</a><a href="/?campaign">Campaign</a><a href="/#watch">Watch</a><a href="/scenarios/">Scenarios</a><a href="/units/">Units</a>${ratings ? '<a href="/ratings/">Ratings</a>' : ""}</nav>
<a class="cta" href="/#play">Play</a>
<button class="menu" type="button" popovertarget="site-nav" aria-label="Menu"><svg width="22" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M1 2h20M1 8h20M1 14h20"/></svg></button>
</div></header>`;
}

export function notFound(siteName: string, ratings: boolean, title = "No such replay", text = "This link does not lead to a shared replay. It may have been cut short when it was copied."): Response {
  return new Response(
    `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title} · ${escape(siteName)}</title>
<meta name="robots" content="noindex">
<link rel="icon" href="/thumbnail.png">
${SHARED_STYLE}
<style>
  body { margin: 0; background: var(--bg); color: var(--text); font-size: 17px; line-height: 1.5; }
  main { max-width: 560px; margin: 0 auto; padding: 96px 24px; }
  h1 { margin: 0 0 10px; font-size: 36px; line-height: 1.15; font-weight: 600; color: var(--text-strong); }
  main a { color: var(--brass-strong); }
</style>
</head>
<body>
${header(siteName, ratings)}
<main><h1>${title}</h1><p>${text} <a href="/#watch">Watch another match</a>, or <a href="/">go to ${escape(siteName)}</a>.</p></main>
${FOOTER}
</body>
</html>`,
    { status: 404, headers: { "content-type": "text/html; charset=utf-8", ...SECURITY_HEADERS } },
  );
}
