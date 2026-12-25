/** From calm to urgent. Nobody can say with `unclear`, which is neither an alarm nor a promise. */
export type Mood = 'unclear' | 'enough' | 'tight' | 'short' | 'empty';

/** Whether a limit lasts until it comes back. Times are seconds since 1970. */
export interface PaceOutlook {
  mood: Mood;
  /** Only with `unclear`. */
  why: 'new' | 'few' | 'stale' | 'no_reset' | null;
  /** An alarm that cannot wait. */
  pressing: boolean;
  starts_at: number | null;
  resets_at: number | null;
  /** Whether nothing was used at the beginning. */
  from_zero: boolean;
  /** When, and percent used. The forecast begins at the last one. */
  readings: [number, number][];
  /** Percent, and more than 100 if there is not enough. */
  at_reset: { low: number; about: number; high: number } | null;
  /** Only with `short`. */
  runs_out_at: number | null;
  /** Percent of the speed that is too much. Only with `short`. */
  cut: number | null;
}
