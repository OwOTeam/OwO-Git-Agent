import { expect, test } from 'vitest';
import type { PaceOutlook } from '../src/api/pace';
import type { Plan } from '../src/api/types';
import { alarmOf, countdown, drawingOf, isPresent, longText, marksOf, placesOf, present, shareOf } from '../src/lib/pace';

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

test('the same alarm keeps its name until the reset', () => {
  const of = (change: Partial<PaceOutlook>, watched = true) => alarmOf(placesOf([{ ...plan('claude', [300, pace({ ...short, ...change })]), watched }], START + 2 * HOUR)[0]!);
  expect(of({})!.key).toBe(of({ resets_at: RESET + 20, pressing: true })!.key);
  expect([of({})!.level, of({ pressing: true })!.level]).toEqual([1, 2]);
  expect(of({})!.key).not.toBe(of({ resets_at: RESET + 5 * HOUR })!.key);
  expect(of({}, false)).toBe(null);
  expect(of({ mood: 'tight' })).toBe(null);
  expect(isPresent(of({})!.key, RESET - 1) && !isPresent(of({})!.key, RESET + HOUR)).toBe(true);
});

test('after the reset, the old forecast is over', () => {
  const now = present(pace(short), RESET);
  expect([now.mood, now.why, now.readings, now.runs_out_at]).toEqual(['unclear', 'new', [], null]);
  expect(present(pace(short), RESET - 1).mood).toBe('short');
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
