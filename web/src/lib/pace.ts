import type { Mood, PaceOutlook } from '../api/pace';
import type { Plan, PlanWindow } from '../api/types';

/** Percent from which "about 74 %" would sound too sure. */
const VAGUE = 15;
/** Seconds. Longer times do not count down by the second. */
const BY_SECONDS = 90 * 60;
const HOUR = 3600;
const DAY = 24 * HOUR;

/** What asks for more attention is higher. What nobody can say is not better than enough. */
export const URGENCY: Record<Mood, number> = { unclear: 0, enough: 0, tight: 1, short: 2, empty: 3 };
/** The same, where an alarm that cannot wait comes before one that can. */
export const urgencyOf = ({ mood, pressing }: PaceOutlook) => URGENCY[mood] + (mood === 'short' && pressing ? 0.5 : 0);

/** A period that has ended meanwhile says nothing about the present one. */
export function present(pace: PaceOutlook, now: number): PaceOutlook {
  if (pace.resets_at === null || pace.resets_at > now) return pace;
  return { ...pace, mood: 'unclear', why: 'new', pressing: false, starts_at: null, resets_at: null, readings: [], at_reset: null, runs_out_at: null, cut: null };
}

/** An alarm whose time has come. Whether it was right shows only the next reading. */
export const isOver = (pace: PaceOutlook, now: number) => pace.mood === 'short' && pace.runs_out_at !== null && pace.runs_out_at <= now;

/** When what the page says will no longer be true, although nobody has read anything: something is used up, or comes back. */
export function nextMoment(plans: Plan[], now: number): number | null {
  const moments = plans.flatMap(({ windows }) => windows.flatMap(({ pace }) => [pace.mood === 'short' ? pace.runs_out_at : null, pace.resets_at]));
  const ahead = moments.filter((at) => at !== null && at > now) as number[];
  return ahead.length ? Math.min(...ahead) : null;
}

export const windowKey = ({ minutes, scope }: PlanWindow) => `${minutes} ${scope ?? ''}`;

export interface PacePlace {
  plan: Plan;
  /** The shortest first. */
  windows: PlanWindow[];
  /** The one that is most urgent. */
  first: PlanWindow;
}

/** One place for each account. They keep their order, whatever happens. */
export function placesOf(plans: Plan[], now: number): PacePlace[] {
  return plans
    .filter((plan) => plan.windows.length > 0)
    .sort((a, b) => a.name.localeCompare(b.name, 'en'))
    .map((plan) => {
      const windows = plan.windows
        .map((window) => {
          const pace = present(window.pace, now);
          // All of it is back.
          return pace === window.pace ? window : { ...window, pace, left: 100 };
        })
        .sort((a, b) => (a.minutes ?? Infinity) - (b.minutes ?? Infinity));
      const first = windows.reduce((most, one) => (urgencyOf(one.pace) > urgencyOf(most.pace) ? one : most));
      return { plan, windows, first };
    });
}

/** A limit that does not last. It has the same name until its reset, and `level` goes up when it gets worse. */
export interface Pressure {
  window: PlanWindow;
  key: string;
  level: number;
}

/** All of an account, the most urgent first. Whoever does not want to be warned has none. */
export function pressuresOf({ plan, windows }: PacePlace): Pressure[] {
  if (!plan.watched) return [];
  return windows
    .filter(({ pace }) => URGENCY[pace.mood] >= URGENCY.short)
    .map((window) => ({ window, key: `${plan.agent} ${windowKey(window)} ${roundReset(window.pace.resets_at)}`, level: urgencyOf(window.pace) }))
    .sort((a, b) => b.level - a.level);
}

/** Those that are told. That something is used up is told with the other limits. */
export const alarmsOf = (place: PacePlace) => pressuresOf(place).filter(({ window }) => window.pace.mood === 'short');

export type Levels = Record<string, number>;
export const levelsOf = (pressures: Pressure[]): Levels => Object.fromEntries(pressures.map(({ key, level }) => [key, level]));
/** Whether there is something that was not there, or was not so bad. */
export const hasNews = (known: Levels, pressures: Pressure[]) => pressures.some(({ key, level }) => (known[key] ?? 0) < level);

/** The user opened or closed the row by hand, and what they knew then. */
export interface Choice {
  isOpen: boolean;
  worst: number;
  known: Levels;
}

/** Whatever the user chose holds until something is new. Then the row opens by itself. */
export function isRowOpen(choice: Choice | null, worst: number, pressures: Pressure[]): boolean {
  const holds = choice && choice.worst >= worst && !hasNews(choice.known, pressures);
  return holds ? choice.isOpen : worst > 0;
}

/** What is left of a choice when it gets calmer: it says nothing about the next time. */
export function calmer(choice: Choice | null, worst: number): Choice | null {
  if (!choice || worst >= choice.worst) return choice;
  return worst > 0 ? { ...choice, worst } : null;
}

/** The limit the user picked in a card, and what they knew then. */
export interface Pick {
  key: string;
  known: Levels;
}

/** What a card shows: what was picked, until something is new. Else the alarm nobody has seen, or the most urgent limit. */
export function shownOf(place: PacePlace, pick: Pick | null, unseen: Pressure[]): PlanWindow {
  const picked = pick && !hasNews(pick.known, pressuresOf(place)) ? place.windows.find((window) => windowKey(window) === pick.key) : undefined;
  return picked ?? unseen[0]?.window ?? place.first;
}

/** Two answers about the same reset can differ by seconds. */
const ROUGHLY = 600;
const roundReset = (at: number | null) => Math.round((at ?? 0) / ROUGHLY);
/** Whether the period of such an alarm still goes on. */
export const isPresent = (key: string, now: number) => (Number(key.split(' ').at(-1)) + 1) * ROUGHLY > now;

export const usedOf = ({ pace, left }: PlanWindow) => pace.readings.at(-1)?.[1] ?? 100 - left;

/** Percent at the reset: one number if it is quite sure, or from where to where. */
export function shareOf(pace: PaceOutlook): { about: number } | { low: number; high: number } | null {
  const share = pace.at_reset;
  if (!share) return null;
  const [low, about, high] = [share.low, share.about, share.high].map((percent) => Math.min(100, percent)) as [number, number, number];
  return high - low > VAGUE ? { low, high } : { about };
}

/** `49:39`, or nothing if it is so long that seconds do not matter. */
export function countdown(seconds: number): string | null {
  if (seconds >= BY_SECONDS) return null;
  const left = Math.max(0, Math.floor(seconds));
  return `${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`;
}

/** Such as `50 min`, `3 hr 12 min` or `2 days 5 hr`. */
export function longText(seconds: number, language: string): string {
  const [big, small] = seconds >= 2 * DAY ? (['day', 'hour'] as const) : (['hour', 'minute'] as const);
  const [size, part] = big === 'day' ? [DAY, HOUR] : [HOUR, 60];
  const all = Math.max(1, Math.round(seconds / part));
  const values = [[big, Math.floor((all * part) / size)], [small, all % (size / part)]] as const;
  const write = (unit: string, value: number) => new Intl.NumberFormat(language, { style: 'unit', unit, unitDisplay: 'short' }).format(value);
  const text = values.filter(([, value]) => value > 0).map(([unit, value]) => write(unit, value)).join(' ');
  // In Chinese, a space as in "2 步" beside it.
  return text.replace(/(\d)(?=\p{Script=Han})/gu, '$1 ');
}

const CLOCK = { hour: '2-digit', minute: '2-digit' } as const;
const isToday = (at: number, now: number) => new Date(at * 1000).toDateString() === new Date(now * 1000).toDateString();
const dayStyle = (at: number, now: number, length: 'short' | 'long') =>
  Math.abs(at - now) < 6 * DAY ? ({ weekday: length } as const) : ({ month: length, day: 'numeric' } as const);

/** The time of day, with the day of the week if it is not today. For labels. */
export function whenText(at: number, now: number, language: string): string {
  const day = isToday(at, now) ? {} : dayStyle(at, now, 'short');
  return new Intl.DateTimeFormat(language, { ...day, ...CLOCK }).format(at * 1000);
}

/** The parts of the same moment for a sentence, where words such as "on" and "at" stand between them. */
export function momentOf(at: number, now: number, language: string): { day: string | null; time: string } {
  const time = new Intl.DateTimeFormat(language, CLOCK).format(at * 1000);
  return { day: isToday(at, now) ? null : new Intl.DateTimeFormat(language, dayStyle(at, now, 'long')).format(at * 1000), time };
}

/** Full hours, or midnights of a longer period, as many as fit. */
export function marksOf(from: number, to: number, most: number): { at: number; isDay: boolean }[] {
  const isDay = to - from > 2 * DAY;
  const marks: { at: number; isDay: boolean }[] = [];
  const step = Math.max(1, Math.ceil((to - from) / (isDay ? DAY : HOUR) / Math.max(1, most)));
  const first = new Date(from * 1000);
  // By the calendar: two days a year are not 24 hours long.
  for (let count = 1; ; count += step) {
    const { 0: year, 1: month, 2: day, 3: hour } = [first.getFullYear(), first.getMonth(), first.getDate(), first.getHours()] as const;
    const at = (isDay ? new Date(year, month, day + count) : new Date(year, month, day, hour + count)).getTime() / 1000;
    if (at >= to) return marks;
    marks.push({ at, isDay });
  }
}

export type Point = [number, number];

export interface PaceDrawing {
  /** The line of what was used. It begins with a guess if nobody has read there. */
  guessed: Point[];
  past: Point[];
  now: Point;
  /** Between the calm and the quick end. */
  band: Point[];
  /** Where the forecast ends: at the reset, or where nothing is left. */
  end: Point | null;
  /** From when to when there is nothing. */
  without: [number, number] | null;
}

/** All lines of the picture. `x` and `y` turn a time and percent into a place. */
export function drawingOf(pace: PaceOutlook, x: (at: number) => number, y: (used: number) => number): PaceDrawing | null {
  const { starts_at: start, resets_at: reset, readings, at_reset: share } = pace;
  const last = readings.at(-1);
  if (start === null || reset === null || !last || last[0] < start) return null;
  const point = ([at, used]: [number, number]): Point => [x(at), y(Math.min(100, used))];
  const first = readings.find(([at]) => at >= start)!;
  const now = point(last);
  // Where a line to `percent` at the reset leaves the picture.
  const full = (percent: number) => last[0] + ((100 - last[1]) / (percent - last[1])) * (reset - last[0]);
  let band: Point[] = [];
  if (share) {
    band = [now];
    if (share.high > 100) band.push([x(full(share.high)), y(100)]);
    band.push(point([reset, share.high]));
    if (share.low > 100) band.push([x(full(share.low)), y(100)]);
    else band.push(point([reset, share.low]));
  }
  const out = pace.mood === 'empty' ? last[0] : pace.runs_out_at;
  return {
    guessed: pace.from_zero && first[0] > start ? [[x(start), y(0)], point(first)] : [],
    past: readings.filter(([at]) => at >= start).map(point),
    now,
    band,
    end: pace.runs_out_at !== null ? [x(pace.runs_out_at), y(100)] : share ? point([reset, share.about]) : null,
    without: out === null ? null : [x(out), x(reset)],
  };
}

export const pathOf = (points: Point[]) => points.map(([x, y], at) => `${at ? 'L' : 'M'}${x.toFixed(1)} ${y.toFixed(1)}`).join('');

/** About how wide a text is, so that two do not cover each other. */
export const widthOf = (text: string) => [...text].reduce((sum, sign) => sum + (/\p{Script=Han}/u.test(sign) ? 12 : /[ .:,1il]/.test(sign) ? 4 : 7.2), 0);
