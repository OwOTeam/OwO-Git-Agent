import { expect, test } from 'vitest';
import type { PaceOutlook } from '../src/api/pace';
import type { Plan } from '../src/api/types';
import { translate } from '../src/i18n';
import {
  alarmsOf, calmer, countdown, drawingOf, hasNews, isOver, isPresent, isRowOpen, levelsOf, longText, marksOf, momentOf, nextMoment, placesOf, present, pressuresOf, shareOf, shownOf, usedOf,
  windowKey, type Choice,
} from '../src/lib/pace';

const HOUR = 3600;
const START = Date.UTC(2026, 11, 25, 8) / 1000;
const RESET = START + 5 * HOUR;
const pace = (change: Partial<PaceOutlook> = {}): PaceOutlook => ({
  mood: 'enough', why: null, pressing: false, starts_at: START, resets_at: RESET, from_zero: true,
  readings: [[START + HOUR, 10], [START + 2 * HOUR, 30]], at_reset: { low: 60, about: 66, high: 72 }, runs_out_at: null, cut: null, ...change,
});
const plan = (agent: 'claude' | 'codex', ...paces: [number, PaceOutlook][]) =>
  ({ agent, name: agent === 'claude' ? 'Claude Code' : 'Codex', watched: true, windows: paces.map(([minutes, one]) => ({ minutes, scope: null, left: 70, level: 'ok', resets_at: null, pace: one })) }) as Plan;
const short = { mood: 'short', runs_out_at: START + 3 * HOUR, cut: 40, at_reset: { low: 90, about: 140, high: 160 } } as const;

test('every account keeps its place, and shows its most urgent limit first', () => {
  const places = placesOf([plan('codex', [300, pace()]), plan('claude', [10_080, pace(short)], [300, pace()])], START + 2 * HOUR);
  expect(places.map((one) => one.plan.agent)).toEqual(['claude', 'codex']);
  expect(places[0]!.windows.map((one) => one.minutes)).toEqual([300, 10_080]);
  expect(places[0]!.first.minutes).toBe(10_080);
  // What nobody can say does not push itself forward.
  expect(placesOf([plan('claude', [10_080, pace()], [300, pace({ mood: 'unclear' })])], START)[0]!.first.minutes).toBe(300);
  expect(placesOf([plan('claude')], START)).toEqual([]);
});

const NOW = START + 2 * HOUR;
const placeOf = (...paces: [number, PaceOutlook][]) => placesOf([plan('claude', ...paces)], NOW)[0]!;
const pressing = { ...short, pressing: true } as const;

test('an alarm that cannot wait comes before one that can', () => {
  const place = placeOf([300, pace(short)], [10_080, pace(pressing)]);
  expect(place.first.minutes).toBe(10_080);
  expect(alarmsOf(place).map(({ window }) => window.minutes)).toEqual([10_080, 300]);
  // Used up is worse, whatever else there is. Of equal ones, the shortest comes first.
  expect(placeOf([300, pace(pressing)], [10_080, pace({ mood: 'empty', pressing: true })]).first.minutes).toBe(10_080);
  expect(placeOf([10_080, pace(short)], [300, pace(short)]).first.minutes).toBe(300);
});

test('the same alarm keeps its name until the reset', () => {
  const of = (change: Partial<PaceOutlook>, watched = true) => alarmsOf(placesOf([{ ...plan('claude', [300, pace({ ...short, ...change })]), watched }], NOW)[0]!)[0];
  const { key, level } = of({})!;
  expect(of({ resets_at: RESET + 20, pressing: true })!.key).toBe(key);
  expect(of({ pressing: true })!.level).toBeGreaterThan(level);
  expect(of({ resets_at: RESET + 5 * HOUR })!.key).not.toBe(key);
  expect(of({}, false)).toBe(undefined);
  expect(of({ mood: 'tight' })).toBe(undefined);
  expect(isPresent(key, RESET - 1) && !isPresent(key, RESET + HOUR)).toBe(true);
});

test('a row that was closed opens again for whatever is new, and for nothing else', () => {
  const alarm = pressuresOf(placeOf([300, pace(short)]));
  const closed: Choice = { isOpen: false, worst: 2, known: levelsOf(alarm) };
  expect([isRowOpen(null, 0, []), isRowOpen(null, 1, []), isRowOpen(null, 2, alarm)]).toEqual([false, true, true]);
  expect(isRowOpen(closed, 2, alarm)).toBe(false);
  // It cannot wait any longer; another limit; the next period.
  expect(isRowOpen(closed, 2, pressuresOf(placeOf([300, pace(pressing)])))).toBe(true);
  expect(isRowOpen(closed, 2, pressuresOf(placeOf([300, pace(short)], [10_080, pace(short)])))).toBe(true);
  expect(isRowOpen(closed, 2, pressuresOf(placeOf([300, pace({ ...short, resets_at: RESET + 5 * HOUR })])))).toBe(true);
  // One alarm less is no news.
  const both = { ...closed, known: levelsOf(pressuresOf(placeOf([300, pace(pressing)], [10_080, pace(short)]))) };
  expect(isRowOpen(both, 2, alarm)).toBe(false);
  // What was opened by hand stays open.
  expect(isRowOpen({ isOpen: true, worst: 0, known: {} }, 0, [])).toBe(true);
});

test('when it gets calmer, a choice says nothing about the next time', () => {
  const closed: Choice = { isOpen: false, worst: 2, known: {} };
  expect(calmer(closed, 2)).toBe(closed);
  expect(calmer(closed, 3)).toBe(closed);
  expect(calmer(closed, 0)).toBe(null);
  const left = calmer(closed, 1);
  expect([isRowOpen(left, 1, []), isRowOpen(left, 2, [])]).toEqual([false, true]);
  expect(calmer(null, 0)).toBe(null);
});

test('a card shows what was picked until another limit has an alarm', () => {
  const calm = placeOf([300, pace()], [10_080, pace()]);
  const week = { key: windowKey(calm.windows[1]!), known: levelsOf(pressuresOf(calm)) };
  expect(shownOf(calm, null, []).minutes).toBe(300);
  expect(shownOf(calm, week, []).minutes).toBe(10_080);
  const loud = placeOf([300, pace(short)], [10_080, pace()]);
  expect(shownOf(loud, week, alarmsOf(loud)).minutes).toBe(300);
  // Picked again, although the alarm goes on.
  const again = { ...week, known: levelsOf(pressuresOf(loud)) };
  expect(shownOf(loud, again, alarmsOf(loud)).minutes).toBe(10_080);
  expect(hasNews(again.known, pressuresOf(placeOf([300, pace(pressing)])))).toBe(true);
  // An alarm nobody has seen comes before a worse one that was answered.
  const two = placeOf([300, pace(pressing)], [10_080, pace(short)]);
  expect(shownOf(two, null, alarmsOf(two).slice(1)).minutes).toBe(10_080);
});

test('a time that has passed is no countdown any more', () => {
  const alarm = pace(short);
  expect([isOver(alarm, START + 3 * HOUR - 1), isOver(alarm, START + 3 * HOUR), isOver(pace(), RESET)]).toEqual([false, true, false]);
  const plans = [plan('claude', [300, alarm]), plan('codex', [300, pace({ resets_at: START + 4 * HOUR })])];
  expect([NOW, START + 3 * HOUR, START + 4 * HOUR, RESET].map((now) => nextMoment(plans, now))).toEqual([START + 3 * HOUR, START + 4 * HOUR, RESET, null]);
});

test('says the day and the time as one says them', () => {
  const at = (language: 'de' | 'en' | 'zh-CN', moment: number, now: number) => {
    const { day, time } = momentOf(moment, now, language);
    return day ? translate(language, 'pace.on_day', { day, time }) : translate(language, 'pace.at_time', { time });
  };
  // By the clock of this computer, wherever it is.
  const monday = new Date(2026, 11, 28, 9).getTime() / 1000;
  expect([at('de', monday, monday - HOUR), at('de', monday, monday - 24 * HOUR)]).toEqual(['um 09:00', 'am Montag um 09:00']);
  expect(at('en', monday, monday - 24 * HOUR)).toMatch(/^on Monday at 09:00\sAM$/);
  expect(at('zh-CN', monday, monday - 24 * HOUR)).toBe('星期一 09:00');
  expect(at('de', monday, monday - 20 * 24 * HOUR)).toBe('am 28. Dezember um 09:00');
});

test('after the reset, the old forecast is over', () => {
  const now = present(pace(short), RESET);
  expect([now.mood, now.why, now.readings, now.runs_out_at]).toEqual(['unclear', 'new', [], null]);
  expect(present(pace(short), RESET - 1).mood).toBe('short');
  // And all of it is there again.
  const [before, after] = [RESET - 1, RESET].map((at) => placesOf([plan('claude', [300, pace({ mood: 'empty', readings: [[START + HOUR, 100]] })])], at)[0]!.first);
  expect([usedOf(before!), usedOf(after!)]).toEqual([100, 0]);
});

test('says one number only if it is quite sure', () => {
  expect(shareOf(pace())).toEqual({ about: 66 });
  expect(shareOf(pace({ at_reset: { low: 60, about: 80, high: 130 } }))).toEqual({ low: 60, high: 100 });
  expect(shareOf(pace({ at_reset: null }))).toBe(null);
});

test('counts down by the second only when it matters', () => {
  expect([countdown(2979), countdown(5), countdown(-3), countdown(90 * 60)]).toEqual(['49:39', '0:05', '0:00', null]);
  expect([longText(50 * 60, 'en'), longText(3 * HOUR + 700, 'en'), longText(53 * HOUR, 'en'), longText(1, 'en')]).toEqual(['50 min', '3 hr 12 min', '2 days 5 hr', '1 min']);
  expect(longText(50 * 60, 'zh-CN')).toBe('50 分钟');
});

test('marks full hours, or the days of a week', () => {
  const hours = marksOf(START + 600, START + 5 * HOUR + 600, 8);
  expect(hours.map(({ at }) => (at - START) / HOUR)).toEqual([1, 2, 3, 4, 5]);
  expect(marksOf(START, RESET, 2).length).toBe(2);
  const days = marksOf(START, START + 7 * 24 * HOUR, 8);
  expect(days.length === 7 && days.every(({ at, isDay }) => isDay && new Date(at * 1000).getHours() === 0)).toBe(true);
});

test('draws the line that was read, and where it leads', () => {
  const draw = (one: PaceOutlook) => drawingOf(one, (at) => (at - START) / HOUR, (used) => used)!;
  const calm = draw(pace());
  expect([calm.guessed, calm.now, calm.end, calm.without]).toEqual([[[0, 0], [1, 10]], [2, 30], [5, 66], null]);
  expect(calm.band).toEqual([[2, 30], [5, 72], [5, 60]]);

  const alarm = draw(pace(short));
  expect([alarm.end, alarm.without]).toEqual([[3, 100], [3, 5]]);
  // The quick end leaves the picture on its way, and the calm one does not.
  expect(alarm.band.length).toBe(4);
  expect(Math.abs(alarm.band[1]![0] - (2 + (70 / 130) * 3)) < 1e-9).toBe(true);

  expect(draw(pace({ mood: 'empty', at_reset: null })).without).toEqual([2, 5]);
  expect(draw(pace({ from_zero: false })).guessed).toEqual([]);
  // It does not know the period, so there is nothing to draw.
  expect(drawingOf(pace({ resets_at: null }), Number, Number)).toBe(null);
  expect(drawingOf(pace({ readings: [] }), Number, Number)).toBe(null);
});
