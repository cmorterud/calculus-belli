// The page a watch link leads to (/w/:id): who plays what where, for link previews and for whoever
// follows it, and Watch, which opens the match in the game a few minutes behind the players
// (src/watch.ts). Once the match is over it can still be watched from its start, for as long as the
// server keeps it.

import { SECURITY_HEADERS } from "./headers";
import type { Env } from "./match";
import { FACTION_IDS, TURN_MS, type MatchSettings, type PlayerInfo } from "./protocol";
import { CARD_STYLE, COUNTER_TAG, COUNTS_TAG, FACTIONS, FOOTER, SHARED_STYLE, escape, header, mapFacts, notFound, unitsNow } from "./replays";

/** What the match says of itself (`Match.summary`). */
interface Summary {
  id: string;
  phase: "waiting" | "running" | "ended";
  settings: MatchSettings;
  players: PlayerInfo[];
  turn: number;
  behind: number;
  /** All of it has been played, though it may be a while yet until it counts as ended. */
  over: boolean;
}

/** GET /w/:id. */
export async function watchPage(parts: string[], env: Env, origin: string, siteName: string, ratings: boolean): Promise<Response> {
  const id = (parts[1] ?? "").toLowerCase();
  const none = () => notFound(siteName, ratings, "No such match", "This link does not lead to an online match. It may have been cut short when it was copied, or the match may have been deleted: they are kept for 30 days.");
  if (!/^[a-z0-9]{6,16}$/.test(id) || parts.length > 2) return none();
  const answer = await env.MATCH.get(env.MATCH.idFromName(id)).fetch(new Request("https://match/info"));
  if (!answer.ok) return none();
  const match = (await answer.json()) as Summary;
  const units = await unitsNow(env.ASSETS, origin);
  // A match is watched by playing it from its orders, which takes the same units.
  const stale = Boolean(units && !match.settings.version.endsWith(units));
  return new Response(page(match, origin, siteName, stale, ratings), { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "public, max-age=10", ...SECURITY_HEADERS } });
}

/** How far behind the players a watcher is, in words. */
function delay(turns: number): string {
  const seconds = Math.round((turns * TURN_MS) / 1000);
  const [count, unit] = seconds >= 60 ? [Math.round(seconds / 60), "minute"] : [seconds, "second"];
  return `${count} ${unit}${count === 1 ? "" : "s"}`;
}

/** Who plays whom, as far as the seats are taken: "Ann & Cy vs Ben". */
function sidesOf({ players, settings }: Summary): string {
  const names = (blue: boolean) => players.filter(({ slot }) => slot < settings.per_team === blue).map(({ name }) => name).join(" & ");
  const sides = [names(true), names(false)].filter(Boolean);
  return sides.length > 1 ? sides.join(" vs ") : sides[0] ? `${sides[0]}'s match` : "A match";
}

function mapOf(map: unknown) {
  try {
    return mapFacts(map as Parameters<typeof mapFacts>[0]);
  } catch {
    // Whoever made the match sent none that the game knows.
    return { name: "Custom map", picture: "social-preview.png" };
  }
}

function page(match: Summary, origin: string, siteName: string, stale: boolean, ratings: boolean): string {
  const { id, settings, players } = match;
  const phase = match.over ? "ended" : match.phase;
  const map = mapOf(settings.map);
  const size = `${settings.per_team}v${settings.per_team}`;
  const never = phase === "ended" && match.turn === 0;
  const title = `${phase === "ended" ? "" : "Watch live: "}${sidesOf(match)}, ${map.name} ${size}`;
  const late = delay(match.behind);
  const about = never
    ? "This match ended before it began, so there is nothing to watch."
    : stale
      ? "The units have changed since this match was played, so it would no longer play out the same and the game cannot show it."
      : phase === "waiting"
        ? `The match has not started yet. Open it now and wait, or come back: you can watch from about ${late} after it starts.`
        : phase === "running"
          ? `The match is being played now. You watch it about ${late} behind the players, so that nobody can use it to cheat.`
          : "The match is over. You can still watch it from the start.";
  const description = phase === "ended" ? about : `Watch this match in your browser as it is played, about ${late} behind the players. ${siteName} is a free real-time strategy game.`;
  const address = `${origin}/w/${id}`;
  const watch = `/?spectate=${id}`;
  const team = (blue: boolean) =>
    players
      .filter(({ slot }) => slot < settings.per_team === blue)
      .map((player) => `<li>${escape(player.name)} <small>${escape(FACTIONS[FACTION_IDS.indexOf(player.faction)] ?? "")}</small></li>`)
      .join("") || "<li><small>Nobody yet</small></li>";
  const canWatch = !never && !stale;
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escape(title)} · ${escape(siteName)}</title>
<meta name="description" content="${escape(description)}">
<link rel="canonical" href="${escape(address)}">
<meta name="robots" content="noindex">
<meta property="og:type" content="website">
<meta property="og:site_name" content="${escape(siteName)}">
<meta property="og:url" content="${escape(address)}">
<meta property="og:title" content="${escape(title)}">
<meta property="og:description" content="${escape(description)}">
<meta property="og:image" content="${escape(`${origin}/${map.picture}`)}">
<meta property="og:image:alt" content="${escape(`The map, ${map.name}`)}">
<meta name="twitter:card" content="summary">
<link rel="icon" href="/thumbnail.png">
${SHARED_STYLE}
${COUNTS_TAG}
${CARD_STYLE}
</head>
<body>
${header(siteName, ratings)}
<main>
  <div class="card">
    <img src="/${escape(map.picture)}" alt="${escape(`The map, ${map.name}`)}">
    <div>
      <h1>${escape(map.name)} ${size}</h1>
      <p class="facts">${phase === "waiting" ? "Waiting to start" : phase === "running" ? "Being played now" : "Over"} &middot; ${settings.fog ? "fog of war" : "no fog of war"}</p>
      <div class="sides">
        <div class="blue"><h2>Blue</h2><ul>${team(true)}</ul></div>
        <div class="red"><h2>Red</h2><ul>${team(false)}</ul></div>
      </div>
      <p${canWatch ? "" : ` class="stale"`}>${escape(about)}</p>
      <div class="actions">
        ${canWatch ? `<a class="button primary" href="${escape(watch)}">Watch</a>${phase === "running" ? `\n        <a class="button ghost" href="${escape(`${watch}&begin=start`)}">Watch from the start</a>` : ""}` : `<a class="button primary" href="/#play">Play a match</a>`}
      </div>
    </div>
  </div>
  <p class="hint">You see both armies, or one side's view: <kbd>V</kbd> switches. <kbd>Space</kbd> pauses, and <kbd>-</kbd> and <kbd>=</kbd> change the speed.</p>
</main>
${FOOTER}
${COUNTER_TAG}
</body>
</html>`;
}
