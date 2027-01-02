// How an online match came out, from what the players' games say of it. The relay plays nothing
// itself: every game runs the whole match, so each honest one reaches the same result on the same
// tick, and says so with its pings. src/match.ts gathers that, and src/players.ts keeps it.
//
// What makes a result:
//
//   - Everyone still there says the same: that is the result ("played").
//   - A side whose players all went for good before the end has lost, whatever the AI goes on to do
//     with their army ("left"). If nobody saw the match out, the side that was deserted first has.
//   - Games that say different things, or of which one plays on past where another says it ended, have no result ("disputed"), and nor has a match that
//     everyone dropped out of at once, or was left in its first two minutes ("unfinished").

/** The side that won, the first seats' (0, Blue) or the others' (1, Red), or neither. */
export type Winner = 0 | 1 | "draw";

export type How = "played" | "left" | "disputed" | "unfinished";

export interface Result {
  /** Null when there is none to speak of. */
  winner: Winner | null;
  how: How;
}

/** What a player's game says of the result, and how far it had played when it first did. */
export interface Claim {
  winner: Winner;
  tick: number;
}

/** When a player went, by the clock and by the match's turns. */
export interface Gone {
  at: number;
  turn: number;
  /** They said so, rather than dropping out. */
  said?: boolean;
}

/** What settling needs to know of a seat (`Seat` in src/match.ts). */
export interface Sat {
  slot: number;
  computer?: unknown;
  left: boolean;
  /** The AI has their units: they went, or were away for longer than the match waits. */
  ai?: boolean;
  /** Their part in the match is over. */
  out?: boolean;
  gone?: Gone;
  claim?: Claim;
}

/** A match left before this turn, two minutes in, has no result. */
export const LEAST_TURNS = 1200;
/** Someone who went this close to the end, 5 s, had seen how it would come out, or had seen it. */
const AT_THE_END_TURNS = 50;
/** Two who dropped out within this of each other may both have been cut off by the same thing. */
export const TOGETHER_MS = 10_000;

export const sideOf = (slot: number, perTeam: number): 0 | 1 => (slot < Math.max(1, perTeam) ? 0 : 1);

const other = (side: 0 | 1): 0 | 1 => (side === 0 ? 1 : 0);

export function winnerOf(said: unknown): Winner | undefined {
  return said === "blue" ? 0 : said === "red" ? 1 : said === "draw" ? "draw" : undefined;
}

/**
 * The result, once there is enough to say, or null. `over` is that nobody is there any more, so that
 * nothing more will come.
 */
export function settle(seats: Sat[], perTeam: number, over: boolean): Result | null {
  const people = seats.filter((seat) => !seat.computer);
  const claims = new Set(people.flatMap((seat) => (seat.claim ? [seat.claim.winner] : [])));
  if (claims.size > 1) return { winner: null, how: "disputed" };

  const isGone = (seat: Sat) => over || seat.left || !!seat.ai;
  const waitedFor = people.filter((seat) => !isGone(seat) && !seat.claim);
  if (claims.size === 1 && waitedFor.length === 0) {
    const end = Math.min(...people.flatMap((seat) => (seat.claim ? [seat.claim.tick] : [])));
    const [deserted] = desertedSides(people, perTeam, (seat) => (seat.left || !!seat.ai) && (seat.gone?.turn ?? 0) + AT_THE_END_TURNS < end);
    return deserted ? left(deserted.side, deserted.turn) : { winner: [...claims][0], how: "played" };
  }
  if (!over) return null;

  const [first, second] = desertedSides(people, perTeam, (seat) => !!seat.gone).sort((a, b) => a.at - b.at);
  if (!first) return { winner: null, how: "unfinished" };
  if (second && !first.said && second.at - first.at < TOGETHER_MS) return { winner: null, how: "unfinished" };
  return left(first.side, first.turn);
}

function left(side: 0 | 1, turn: number): Result {
  return turn < LEAST_TURNS ? { winner: null, how: "unfinished" } : { winner: other(side), how: "left" };
}

/**
 * The sides with people on them, all of whom went before their part in the match was over, and when
 * the last of them did.
 */
function desertedSides(people: Sat[], perTeam: number, isGone: (seat: Sat) => boolean): { side: 0 | 1; at: number; turn: number; said: boolean }[] {
  const sides = ([0, 1] as const).flatMap((side) => {
    const theirs = people.filter((seat) => sideOf(seat.slot, perTeam) === side);
    if (theirs.length === 0 || !theirs.every((seat) => isGone(seat) && !seat.claim && !seat.out)) return [];
    const last = theirs.reduce((a, b) => ((b.gone?.at ?? 0) > (a.gone?.at ?? 0) ? b : a));
    return [{ side, at: last.gone?.at ?? 0, turn: last.gone?.turn ?? 0, said: !!last.gone?.said }];
  });
  return sides;
}
