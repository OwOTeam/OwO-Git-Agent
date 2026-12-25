import type { TimeRow, TimeSpan } from '../api/types';

export const RANGES = ['today', 'week', 'all'] as const;
export type Range = (typeof RANGES)[number];

/** Milliseconds since 1970. */
export interface Stretch {
  from: number;
  to: number;
}

const HOUR = 3_600_000;
const DAY = 24 * HOUR;
/** As wide as a day is drawn at least. Without this, half an hour in a week would be a dot. */
const WIDTHS: Record<Range, number> = { today: 560, week: 260, all: 120 };
/** Browsers draw no wider elements reliably, and nobody scrolls that far. */
const WIDEST = 30_000;
/** Room for one label below another. */
const LABEL = 76;
/** Two pieces that are nearer look like one. */
const NEAR = 2;

/** Midnight at the place of the user, some days before or after. A day can have 23 hours. */
function midnight(at: number, days = 0) {
  const day = new Date(at);
  return new Date(day.getFullYear(), day.getMonth(), day.getDate() + days).getTime();
}

const stretchOf = ({ from, to }: TimeSpan): Stretch => ({ from: Date.parse(from), to: Date.parse(to) });

/** What the axis shows: whole days up to now. A week is today and the six days before. */
export function axisOf(range: Range, rows: TimeRow[], now: number): Stretch {
  if (range === 'today') return { from: midnight(now), to: now };
  if (range === 'week') return { from: midnight(now, -6), to: now };
  const first = Math.min(now, ...rows.flatMap(({ busy }) => busy.slice(0, 1).map((span) => stretchOf(span).from)));
  return { from: midnight(first), to: now };
}

/** At least so wide, in pixels. */
export const widthOf = (range: Range, { from, to }: Stretch) => Math.min(WIDEST, Math.max(WIDTHS[range], ((to - from) / DAY) * WIDTHS[range]));

/** The part of the spans that lies on the axis. */
export const within = (spans: TimeSpan[], axis: Stretch): Stretch[] =>
  spans.map(stretchOf).flatMap(({ from, to }) => (to < axis.from || from > axis.to ? [] : [{ from: Math.max(from, axis.from), to: Math.min(to, axis.to) }]));

export const lengthOf = (stretches: Stretch[]) => stretches.reduce((sum, { from, to }) => sum + (to - from) / 1000, 0);

/** Several that would be drawn as one become one, however many acts there are. */
export function pieces(stretches: Stretch[], axis: Stretch, width: number): Stretch[] {
  const near = ((axis.to - axis.from) / width) * NEAR;
  const found: Stretch[] = [];
  for (const { from, to } of stretches) {
    const last = found.at(-1);
    if (last && from - last.to < near) last.to = Math.max(last.to, to);
    else found.push({ from, to });
  }
  return found;
}

/** Where something lies on the axis, as a part of all. */
export const partOf = (at: number, { from, to }: Stretch) => (at - from) / Math.max(to - from, 1);

export interface Tick {
  at: number;
  /** A day begins there. */
  isDay: boolean;
}

/** As many marks as there is room for: hours, or whole days. */
export function ticksOf(axis: Stretch, width: number): Tick[] {
  const room = ((axis.to - axis.from) / width) * LABEL;
  const hours = [1, 2, 3, 6, 12].find((step) => step * HOUR >= room);
  const days = [1, 2, 7, 14, 28, 56].find((step) => step * DAY >= room) ?? Math.ceil(room / DAY);
  const ticks: Tick[] = [];
  for (let day = 0; ; day += hours ? 1 : days) {
    const start = midnight(axis.from, day);
    if (start > axis.to) return ticks;
    ticks.push({ at: start, isDay: true });
    const next = midnight(axis.from, day + 1);
    for (let hour = hours ?? 24; hour < 24; hour += hours ?? 24) {
      const at = new Date(start).setHours(hour);
      if (at < next && at <= axis.to) ticks.push({ at, isDay: false });
    }
  }
}
