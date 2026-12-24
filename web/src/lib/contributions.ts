import type { Contributors, Person } from '../api/types';

export const RANGES = ['all', 'year', 'quarter', 'month'] as const;
export type Range = (typeof RANGES)[number];

export const MEASURES = ['commits', 'added', 'removed'] as const;
export type Measure = (typeof MEASURES)[number];

export type Numbers = Record<Measure, number>;

export interface Bar extends Numbers {
  /** First and last day, such as `2026-12-21`. */
  from: string;
  to: string;
}

export interface Share extends Numbers {
  person: Person;
  bars: Bar[];
}

const DAY = 24 * 60 * 60 * 1000;
const WEEK = 7 * DAY;
const WEEKS: Record<Exclude<Range, 'all'>, number> = { year: 53, quarter: 13, month: 5 };
/** More bars than this get too thin to point at. */
const MOST_BARS = 53;

const day = (time: number) => new Date(time).toISOString().slice(0, 10);

/** Weeks start on Monday, as they do in the data. */
function monday(time: number): number {
  const days = Math.floor(time / DAY) + 3;
  return (days - (((days % 7) + 7) % 7) - 3) * DAY;
}

/**
 * The same bars for everybody, from the first week of the range to today, so
 * that the charts can be compared. A long time gets several weeks per bar.
 */
export function arrange(data: Contributors, range: Range, now: number): { all: Bar[]; shares: Share[] } {
  const last = monday(now);
  const starts = data.people.flatMap((person) => person.weeks.map((week) => Date.parse(week.start)));
  const first = range === 'all' ? Math.min(last, ...starts) : last - (WEEKS[range] - 1) * WEEK;
  const weeks = Math.round((last - first) / WEEK) + 1;
  const size = Math.ceil(weeks / MOST_BARS);
  const count = Math.ceil(weeks / size);
  const empty = (): Bar[] =>
    Array.from({ length: count }, (_, at) => ({
      from: day(first + at * size * WEEK),
      to: day(first + (at + 1) * size * WEEK - DAY),
      commits: 0,
      added: 0,
      removed: 0,
    }));
  const add = (to: Numbers, from: Numbers) => MEASURES.forEach((measure) => (to[measure] += from[measure]));

  const all = empty();
  const shares = data.people.map((person) => {
    const share: Share = { person, bars: empty(), commits: 0, added: 0, removed: 0 };
    for (const week of person.weeks) {
      const at = Math.floor((Date.parse(week.start) - first) / WEEK / size);
      // Clocks of other computers may be ahead.
      const bar = share.bars[Math.min(at, count - 1)];
      if (at < 0 || !bar) continue;
      add(bar, week);
      add(all[Math.min(at, count - 1)]!, week);
      add(share, week);
    }
    return share;
  });
  return { all, shares: shares.filter((share) => share.commits > 0) };
}

/** A round number at or above the highest bar, for the top of the scale. Half of it is a whole number, too. */
export function roundUp(value: number): number {
  if (value <= 1) return 1;
  const unit = 10 ** Math.floor(Math.log10(value));
  const tops = [1, 2, 2.5, 3, 4, 5, 6, 8, 10].map((step) => step * unit);
  return tops.find((top) => top >= value && top % 2 === 0)!;
}
