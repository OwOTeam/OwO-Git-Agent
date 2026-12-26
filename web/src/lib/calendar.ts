import type { Usage, UsageSum } from '../api/types';

const DAY = 24 * 60 * 60 * 1000;
const WEEKS = 53;
const LEVELS = 4;

export type Measure = 'cost' | 'tokens';

export interface CalendarDay {
  /** Such as `2026-12-24`. */
  day: string;
  /** Null if no model was asked. */
  sum: UsageSum | null;
  value: number;
  /** 0 for nothing, up to 4 for the days with the most. */
  level: number;
  /** Weeks are columns and begin on Monday. Both count from 0. */
  week: number;
  weekday: number;
}

const write = (time: number) => new Date(time).toISOString().slice(0, 10);
const weekdayOf = (day: string) => (new Date(day).getUTCDay() + 6) % 7;

export const addDays = (day: string, count: number) => write(Date.parse(day) + count * DAY);

/**
 * The clock of the user, for the service that adds up their days: the name of
 * its time zone, because in many places a day in summer has another clock than
 * one in winter, and how many minutes it is ahead of UTC now, for a name that
 * the service does not know.
 */
export const clock = () => ({ offset: -new Date().getTimezoneOffset(), zone: Intl.DateTimeFormat().resolvedOptions().timeZone });

/** Today for a clock that is `offset` minutes ahead of UTC. */
export const today = (offset: number, now = Date.now()) => write(now + offset * 60_000);

/** How many days a year of whole weeks has that ends with this day. */
export const daysShown = (last: string) => (WEEKS - 1) * 7 + weekdayOf(last) + 1;

const valueOf = (sum: UsageSum, measure: Measure) => (measure === 'cost' ? sum.cost : sum.input + sum.output);

/**
 * Every day of the period. The colour says how a day compares with the others,
 * not how large it is, so that a single expensive day does not make all others pale.
 */
export function calendarDays({ from, to, days }: Pick<Usage, 'from' | 'to' | 'days'>, measure: Measure): CalendarDay[] {
  const sums = new Map(days.map((item) => [item.day, item]));
  const values = days.map((item) => valueOf(item, measure)).filter((value) => value > 0);
  const levelOf = (value: number) => {
    // Free, or the cost is not known. It was used all the same.
    if (value === 0) return 1;
    return Math.ceil((values.filter((other) => other <= value).length / values.length) * LEVELS);
  };
  const first = weekdayOf(from);
  return Array.from({ length: Math.round((Date.parse(to) - Date.parse(from)) / DAY) + 1 }, (_, at) => {
    const day = addDays(from, at);
    const sum = sums.get(day) ?? null;
    const value = sum ? valueOf(sum, measure) : 0;
    return { day, sum, value, level: sum ? levelOf(value) : 0, week: Math.floor((first + at) / 7), weekday: (first + at) % 7 };
  });
}

/** The weeks above which a month is written: where it begins, if there is room for the name. */
export function monthMarks(days: CalendarDay[]): CalendarDay[] {
  const starts = days.filter((item, at) => at === 0 || item.day.endsWith('-01'));
  const last = days.at(-1)?.week ?? 0;
  return starts.filter((item, at) => (starts[at + 1]?.week ?? last + 1) - item.week >= 3);
}

const STEPS: Record<string, number> = { ArrowLeft: -7, ArrowRight: 7, ArrowUp: -1, ArrowDown: 1 };

/** Where a key leads to. Undefined if it is not for the calendar. */
export function dayForKey(key: string, at: string | null, from: string, to: string): string | undefined {
  if (key === 'Home') return from;
  if (key === 'End') return to;
  const step = STEPS[key];
  if (step === undefined) return undefined;
  if (!at) return to;
  const next = addDays(at, step);
  return next < from || next > to ? at : next;
}
