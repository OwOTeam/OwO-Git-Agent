// Which numbers of stars are celebrated. The page and the build both use it, so it is plain JavaScript.
/** @typedef {{ stars: number, since: string | null }} Milestone */
const FRESH_DAYS = 3;

/** Every ten stars. From a thousand on every hundred, or it would never stop. @param {number} stars */
export const milestoneOf = (stars) => stars < 1000 ? Math.floor(stars / 10) * 10 : Math.floor(stars / 100) * 100;
/** @param {number} stars */
export const nextOf = (stars) => milestoneOf(stars) + (stars < 1000 ? 10 : 100);
/** Tens are small, fifties larger, hundreds the largest. @param {number} milestone @returns {1 | 2 | 3} */
export const sizeOf = (milestone) => milestone % 100 === 0 ? 3 : milestone % 50 === 0 ? 2 : 1;

/**
 * The milestone to celebrate for this visitor, or 0. `seen` is the one from the last visit. Somebody who was
 * here before sees a new one. A new visitor only sees one that was reached in the last days, because an old
 * one is no news.
 * @param {number} stars @param {Milestone} built @param {number | null} seen @param {Date} today
 */
export function toCelebrate(stars, built, seen, today) {
  const reached = milestoneOf(stars);
  if (!reached) return 0;
  if (seen !== null) return reached > seen ? reached : 0;
  if (reached > built.stars) return reached;
  return reached === built.stars && built.since && today.getTime() - Date.parse(built.since) < FRESH_DAYS * 86_400_000 ? reached : 0;
}

/**
 * What the next build remembers. A star that is taken back and given again is not celebrated twice.
 * @param {number} stars @param {Milestone | null} before @param {Date} today @returns {Milestone}
 */
export function remember(stars, before, today) {
  const reached = milestoneOf(stars);
  if (before && reached <= before.stars) return before;
  // The first build does not know when the number was reached.
  return { stars: reached, since: before ? today.toISOString().slice(0, 10) : null };
}
