/** A star for this program, and what stays of it. */

export interface Thanks {
  /** The first one from here. Taking it back and giving it again is none. */
  first: boolean;
  /** Which star it is. Null if GitHub did not say, or had it already. */
  number: number | null;
}

/** One on the wall of the office, and the owl with a star on its cap. */
export interface Keepsake {
  has_star: boolean;
  put_away: boolean;
}
