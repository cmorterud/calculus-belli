// A shared replay's picture, as an SVG: the match drawn as a battle plan. Each side's structures
// and its largest movements, read from the orders the replay holds, over the map from above, and
// beside it the sides, the result and the length. The match itself is not simulated here.
//
// Everything in it comes from the replay's checked facts and the site's own map pictures, never
// from a picture a player sends, so a link can only ever show a battle plan.

import type { ReplayFacts, Team } from "./replays";

/** The size link previews are shown at (Open Graph's 1.91:1). */
export const WIDTH = 1200;
export const HEIGHT = 630;
/** The game's fixed-point fraction and terrain cell (crates/sim-core: FP_FRAC_BITS, TERRAIN_CELL_UNITS). */
const FP = 4096;
const CELL = 20;
/** The map's square, drawn the picture's full height at its left. */
const SIDE = HEIGHT;
/** Movements drawn for each side, the largest, and structures. */
const MOST_MOVES = 10;
const MOST_STRUCTURES = 400;
/** Movements that start and end within the same squares of a grid this fine count as one. */
const GRID = 14;
/** Orders read: a match's longest recordings hold tens of thousands. */
const MOST_ORDERS = 200_000;

type Point = [number, number];

/** A movement made again and again: from, to (0 to 1 across the map, north up), and by how many units. */
export interface Move {
  from: Point;
  to: Point;
  units: number;
  attack: boolean;
}

export interface SidePlan {
  structures: Point[];
  moves: Move[];
  orders: number;
}

export type Plan = Record<Team, SidePlan>;

const isNumber = (value: unknown): value is number => typeof value === "number" && Number.isFinite(value);
const point = (value: unknown): Point | null => (Array.isArray(value) && isNumber(value[0]) && isNumber(value[1]) ? [value[0] / FP, value[1] / FP] : null);

interface Given {
  goal: Point;
  attack: boolean;
  units: unknown[];
}

/** Where an order sends its units, for the orders that send them somewhere. */
function sent(name: string, order: Record<string, unknown>): Given | null {
  const units = Array.isArray(order.units) ? order.units : Array.isArray(order.transports) ? order.transports : [];
  if (name === "Faced") {
    const inner = order.order;
    if (typeof inner !== "object" || inner === null) return null;
    const [kind, fields] = Object.entries(inner)[0] ?? [];
    // One order holds one other: no deeper.
    return kind && kind !== "Faced" && typeof fields === "object" && fields ? sent(kind, fields as Record<string, unknown>) : null;
  }
  const at = point(order.goal) ?? (name === "AttackGround" || name === "Unload" || name === "Teleport" ? point(order.point) : null);
  if (!at || !units.length || name === "MoveOrder") return null;
  return { goal: at, attack: name === "AttackMove" || name === "SpreadAttack" || name === "AttackGround" || name === "Unload" || order.attack === true, units };
}

/** Reads the plan from a replay's orders. `size` is the map's width in world units, or none for a
 *  map this server does not know, which is then drawn as wide as what happened on it. */
export function planOf(ticks: unknown[], teams: Team[], size: number | null): Plan {
  const plan: Plan = { Blue: { structures: [], moves: [], orders: 0 }, Red: { structures: [], moves: [], orders: 0 } };
  const moves: Record<Team, (Given & { from: Point })[]> = { Blue: [], Red: [] };
  // Each player's first structure, which their units set out from until they are sent on, and
  // where each unit was last sent.
  const base = new Map<number, Point>();
  const last = new Map<unknown, Point>();
  let read = 0;
  for (const tick of ticks) {
    const commands = (tick as { commands?: unknown } | null)?.commands;
    if (!Array.isArray(commands)) continue;
    for (const given of commands) {
      if (++read > MOST_ORDERS) break;
      const player = Number(given?.player);
      const team = teams[player];
      if (!team || typeof given.command !== "object" || given.command === null) continue;
      const [name, order] = Object.entries(given.command as Record<string, Record<string, unknown>>)[0] ?? [];
      if (!name || typeof order !== "object" || order === null) continue;
      const side = plan[team];
      side.orders++;
      if (name === "Build" && isNumber(order.cell_x) && isNumber(order.cell_y)) {
        const at: Point = [order.cell_x * CELL, order.cell_y * CELL];
        if (!base.has(player)) base.set(player, at);
        side.structures.push(at);
        continue;
      }
      const going = sent(name, order);
      if (!going) continue;
      const from = going.units.map((unit) => last.get(unit)).find((at) => at) ?? base.get(player);
      for (const unit of going.units) last.set(unit, going.goal);
      if (from) moves[team].push({ ...going, from });
    }
  }
  const every = (["Blue", "Red"] as Team[]).flatMap((team) => [...plan[team].structures, ...moves[team].flatMap((move) => [move.from, move.goal])]);
  // The square the map is drawn in: the whole map, or what was used of it with a margin.
  let [left, bottom, width] = [0, 0, size ?? 1];
  if (size === null && every.length) {
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const [x, y] of every) [x0, y0, x1, y1] = [Math.min(x0, x), Math.min(y0, y), Math.max(x1, x), Math.max(y1, y)];
    width = Math.max(x1 - x0, y1 - y0, 1000) * 1.25;
    [left, bottom] = [(x0 + x1 - width) / 2, (y0 + y1 - width) / 2];
  }
  const inside = (value: number) => Math.min(1, Math.max(0, value));
  const place = ([x, y]: Point): Point => [inside((x - left) / width), 1 - inside((y - bottom) / width)];
  const square = (at: Point) => `${Math.floor(at[0] * GRID)},${Math.floor(at[1] * GRID)}`;
  for (const team of ["Blue", "Red"] as Team[]) {
    const structures = new Map<string, Point>();
    for (const at of plan[team].structures) structures.set(at.join(), place(at));
    plan[team].structures = [...structures.values()].slice(0, MOST_STRUCTURES);
    const merged = new Map<string, Move>();
    for (const move of moves[team]) {
      const [from, to] = [place(move.from), place(move.goal)];
      if (Math.hypot(to[0] - from[0], to[1] - from[1]) < 0.08) continue;
      const key = `${square(from)}>${square(to)}`;
      const kept = merged.get(key);
      if (kept) {
        kept.units += move.units.length;
        kept.attack ||= move.attack;
      } else merged.set(key, { from, to, units: move.units.length, attack: move.attack });
    }
    plan[team].moves = [...merged.values()].sort((a, b) => Number(b.attack) - Number(a.attack) || b.units - a.units).slice(0, MOST_MOVES);
  }
  return plan;
}

const COLORS: Record<Team, string> = { Blue: "#5aa2ff", Red: "#ff6a5c" };
const INK = "#0d100c";
const escape = (text: string) => text.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c] as string);
/** Control characters are not XML, and a name may hold any. */
const clean = (text: string) => escape(text.replace(/[\u0000-\u001f\u007f-\u009f\ud800-\udfff\ufffe\uffff]/g, ""));
const n = (value: number) => value.toFixed(1);

/** A text cut to about `width` pixels at `size`, by IBM Plex Sans's average letter. */
function fit(text: string, size: number, width: number): string {
  const most = Math.floor(width / (size * 0.56));
  const letters = [...text];
  return letters.length > most ? `${letters.slice(0, most - 1).join("").trimEnd()}…` : text;
}

function drawMove(move: Move, team: Team, most: number): string {
  const [x0, y0] = [move.from[0] * SIDE, move.from[1] * SIDE];
  const [x1, y1] = [move.to[0] * SIDE, move.to[1] * SIDE];
  const length = Math.hypot(x1 - x0, y1 - y0);
  const width = 2 + 6 * Math.sqrt(move.units / most);
  // It bows to the left of its way, so that one way and the way back do not cover each other.
  const [cx, cy] = [(x0 + x1) / 2 + (y1 - y0) * 0.16, (y0 + y1) / 2 - (x1 - x0) * 0.16];
  const along = Math.hypot(x1 - cx, y1 - cy) || 1;
  const [ux, uy] = [(x1 - cx) / along, (y1 - cy) / along];
  const head = Math.min(length / 2, 8 + width * 2);
  const [bx, by] = [x1 - ux * head, y1 - uy * head];
  const line = `M${n(x0)} ${n(y0)}Q${n(cx)} ${n(cy)} ${n(bx)} ${n(by)}`;
  const tip = `M${n(x1)} ${n(y1)}L${n(bx - uy * head * 0.55)} ${n(by + ux * head * 0.55)}L${n(bx + uy * head * 0.55)} ${n(by - ux * head * 0.55)}Z`;
  const dash = move.attack ? "" : ` stroke-dasharray="${n(width * 2)} ${n(width * 1.6)}"`;
  return `<g opacity="${move.attack ? 0.95 : 0.7}"><path d="${line}" fill="none" stroke="${INK}" stroke-opacity=".6" stroke-width="${n(width + 3)}"/><path d="${tip}" fill="${INK}" fill-opacity=".6" stroke="${INK}" stroke-opacity=".6" stroke-width="3"/><path d="${line}" fill="none" stroke="${COLORS[team]}" stroke-width="${n(width)}"${dash}/><path d="${tip}" fill="${COLORS[team]}"/></g>`;
}

/** The picture. `map` is the map's own picture as a data address, or none to draw it on a grid. */
export function draw(facts: ReplayFacts, plan: Plan, length: string, siteName: string, address: string, map: string | null): string {
  const both: Team[] = ["Blue", "Red"];
  let ground = `<rect width="${SIDE}" height="${SIDE}" fill="#1b2418"/>`;
  if (map) ground = `<image width="${SIDE}" height="${SIDE}" href="${map}"/><rect width="${SIDE}" height="${SIDE}" fill="${INK}" fill-opacity=".15"/>`;
  else for (let i = 1; i < 10; i++) ground += `<path d="M${i * 63} 0V${SIDE}M0 ${i * 63}H${SIDE}" stroke="#3a4634" stroke-width="1"/>`;
  const structures = both.map((team) => plan[team].structures.map(([x, y]) => `<rect x="${n(x * SIDE - 4)}" y="${n(y * SIDE - 4)}" width="8" height="8" fill="${COLORS[team]}" stroke="${INK}" stroke-width="1.5"/>`).join("")).join("");
  const most = Math.max(1, ...both.flatMap((team) => plan[team].moves.map((move) => move.units)));
  // The smallest first, so that the largest lie on top, and the sides by turns.
  const moves = both
    .flatMap((team) => plan[team].moves.map((move) => ({ move, team })))
    .sort((a, b) => a.move.units - b.move.units)
    .map(({ move, team }) => drawMove(move, team, most))
    .join("");

  const x = SIDE + 44;
  const wide = WIDTH - x - 40;
  const text = (at: number, size: number, fill: string, words: string, more = "") => `<text x="${x}" y="${at}" font-size="${size}" fill="${fill}"${more}>${clean(words)}</text>`;
  const bold = ` font-weight="600"`;
  let panel = text(72, 24, "#d1a54e", siteName, bold);
  const title = fit(facts.map, 54, wide);
  panel += text(146, 54, "#f4f1e6", title, bold);
  const result = facts.winner === "Draw" ? "Draw" : facts.winner ? `${facts.winner} won` : "Unfinished";
  panel += text(188, 26, "#b9b8a8", `${facts.per_team}v${facts.per_team} · ${length} · ${result}`);
  let y = 252;
  // Six a side at most, so the lines draw closer the more there are.
  const step = facts.per_team > 4 ? 23 : facts.per_team > 2 ? 30 : 38;
  for (const team of both) {
    const names = facts.players.filter((player) => player.team === team);
    const won = facts.winner === team;
    panel += `<rect x="${x}" y="${y - 20}" width="6" height="${names.length * step + 30}" rx="3" fill="${COLORS[team]}"/>`;
    const at = x + 24;
    panel += `<text x="${at}" y="${y}" font-size="20" font-weight="600" fill="${COLORS[team]}">${team}${won ? " · Winner" : ""}</text>`;
    for (const player of names) {
      y += step;
      const size = facts.per_team > 4 ? 19 : facts.per_team > 2 ? 23 : 28;
      const faction = player.faction ? `<tspan font-size="${size - 6}" font-weight="400" fill="#b9b8a8" dx="12">${clean(player.faction)}</tspan>` : "";
      panel += `<text x="${at}" y="${y}" font-size="${size}" font-weight="600" fill="#f4f1e6">${clean(fit(player.name, size, player.faction ? wide - 220 : wide - 24))}${faction}</text>`;
    }
    y += facts.per_team > 4 ? 44 : 58;
  }
  panel += text(HEIGHT - 40, 21, "#d1a54e", address.replace(/^https?:\/\//, ""), bold);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${WIDTH}" height="${HEIGHT}" viewBox="0 0 ${WIDTH} ${HEIGHT}" font-family="IBM Plex Sans"><rect width="${WIDTH}" height="${HEIGHT}" fill="#161a14"/>${ground}${structures}${moves}<rect x="${SIDE}" width="${WIDTH - SIDE}" height="${HEIGHT}" fill="#161a14"/><rect x="${SIDE}" width="3" height="${HEIGHT}" fill="#d1a54e"/>${panel}</svg>`;
}
