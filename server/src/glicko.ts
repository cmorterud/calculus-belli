// Ratings, by Mark Glickman's Glicko-2 (http://www.glicko.net/glicko/glicko2.pdf). A player has a
// rating, how unsure it is (its deviation) and how erratic they are (volatility). A win over someone
// rated higher moves it more, and a new or long absent player's moves more than a settled one's. Each
// match is rated by itself as it ends. test/glicko.test.mjs works through the paper's own example.

export interface Rating {
  rating: number;
  deviation: number;
  volatility: number;
}

/** Everyone's, before their first rated match: the paper's own. */
export const NEW: Rating = { rating: 1500, deviation: 350, volatility: 0.06 };

/** How much volatility may change; the paper suggests 0.3 to 1.2. */
const TAU = 0.5;
const SCALE = 173.7178;
/** As sure as it gets, so that a rating can always move. */
const LEAST_DEVIATION = 45;

/**
 * How many of the paper's rating periods a day is. It sets how fast a rating grows unsure while its player is
 * away: here, from 60, a settled player's, to 110, where it counts as provisional again, in a year.
 */
const PERIODS_A_DAY = (110 ** 2 - 60 ** 2) / (NEW.volatility * SCALE) ** 2 / 365;

/** Past this a rating is called provisional. */
export const PROVISIONAL = 110;

/** A rating as it stands after this many days without a rated match. */
export function after(days: number, { rating, deviation, volatility }: Rating): Rating {
  const grown = Math.sqrt(deviation ** 2 + (volatility * SCALE) ** 2 * Math.max(0, days) * PERIODS_A_DAY);
  return { rating, deviation: Math.min(grown, NEW.deviation), volatility };
}

/** A player's rating after these matches, each scored 1 for a win, 0.5 for a draw and 0 for a loss. */
export function rate(player: Rating, matches: { against: Rating; score: number }[]): Rating {
  const mu = (player.rating - NEW.rating) / SCALE;
  const phi = player.deviation / SCALE;
  let information = 0;
  let surprise = 0;
  for (const { against, score } of matches) {
    const phiOther = against.deviation / SCALE;
    const g = 1 / Math.sqrt(1 + (3 * phiOther ** 2) / Math.PI ** 2);
    const expected = 1 / (1 + Math.exp(-g * (mu - (against.rating - NEW.rating) / SCALE)));
    information += g ** 2 * expected * (1 - expected);
    surprise += g * (score - expected);
  }
  const variance = 1 / information;
  const volatility = newVolatility(player.volatility, phi, variance, variance * surprise);
  const newPhi = 1 / Math.sqrt(1 / (phi ** 2 + volatility ** 2) + information);
  return { rating: NEW.rating + SCALE * (mu + newPhi ** 2 * surprise), deviation: Math.max(LEAST_DEVIATION, SCALE * newPhi), volatility };
}

/** The paper's step 5, by the Illinois method. */
function newVolatility(sigma: number, phi: number, variance: number, delta: number): number {
  const a = Math.log(sigma ** 2);
  const f = (x: number) => (Math.exp(x) * (delta ** 2 - phi ** 2 - variance - Math.exp(x))) / (2 * (phi ** 2 + variance + Math.exp(x)) ** 2) - (x - a) / TAU ** 2;
  let low = a;
  let high: number;
  if (delta ** 2 > phi ** 2 + variance) high = Math.log(delta ** 2 - phi ** 2 - variance);
  else {
    let k = 1;
    while (f(a - k * TAU) < 0) k += 1;
    high = a - k * TAU;
  }
  let [atLow, atHigh] = [f(low), f(high)];
  for (let i = 0; i < 100 && Math.abs(high - low) > 1e-6; i++) {
    const next = low + ((low - high) * atLow) / (atHigh - atLow);
    const atNext = f(next);
    if (atNext * atHigh <= 0) [low, atLow] = [high, atHigh];
    else atLow /= 2;
    [high, atHigh] = [next, atNext];
  }
  return Math.exp(low / 2);
}
