import { expect, test } from 'vitest';
import type { TimeRow } from '../src/api/types';
import { axisOf, lengthOf, partOf, pieces, ticksOf, widthOf, within, type Stretch } from '../src/lib/timeline';
import { openingPosition, todayTicks } from '../src/logic/timeline';

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
/** At the place of the user, whatever that is. */
const at = (day: number, hour = 0, minute = 0) => new Date(2026, 11, day, hour, minute).getTime();
const span = (from: number, to: number) => ({ from: new Date(from).toISOString(), to: new Date(to).toISOString() });
const row = (...busy: [number, number][]) => ({ busy: busy.map(([from, to]) => span(from, to)) }) as TimeRow;
const now = at(25, 14, 30);

test('today has clock marks in the first hour and leaves room for the current minute', () => {
  const axis = { from: at(25), to: at(25, 0, 26) };
  const ticks = todayTicks(axis);
  expect(ticks.map(({ at }) => (at - axis.from) / MINUTE)).toEqual([0, 5, 10, 15, 20, 26]);
  expect(ticks.every(({ isDay }) => !isDay)).toBe(true);
  expect(todayTicks({ ...axis, to: axis.from + 10_000 })).toHaveLength(1);
  const afternoon = todayTicks({ ...axis, to: now });
  expect(afternoon.at(-1)?.at).toBe(now);
  expect(afternoon.length).toBeLessThan(9);
});

test('all opens near the latest work even when nothing has happened since then', () => {
  const axis = { from: at(1), to: at(31) };
  const track = 3000;
  const room = 500;
  const lines = [
    { busy: [{ from: at(2), to: at(3) }, { from: at(11), to: at(12) }] },
    { busy: [{ from: at(5), to: at(6) }] },
  ];
  const left = openingPosition(lines, axis, track, room);
  expect(left).toBeLessThan(1100);
  expect(left + room).toBeGreaterThan(1100);
  expect(openingPosition(lines, axis, track, track)).toBe(0);
});

test('the axis shows whole days up to now', () => {
  const rows = [row([at(10, 9), at(10, 10)], [at(25, 9), at(25, 10)]), row([at(12, 9), at(12, 10)])];
  expect(axisOf('today', rows, now)).toEqual({ from: at(25), to: now });
  expect(axisOf('week', rows, now)).toEqual({ from: at(19), to: now });
  expect(axisOf('all', rows, now)).toEqual({ from: at(10), to: now });
  expect(axisOf('all', [], now)).toEqual({ from: at(25), to: now });
});

test('only what lies on the axis counts', () => {
  const axis = axisOf('today', [], now);
  const found = within([span(at(24, 9), at(24, 10)), span(at(24, 23), at(25, 1)), span(at(25, 9), at(25, 10))], axis);
  expect(found).toEqual([
    { from: at(25), to: at(25, 1) },
    { from: at(25, 9), to: at(25, 10) },
  ]);
  expect(lengthOf(found)).toBe(2 * 3600);
  expect(partOf(at(25), axis)).toBe(0);
  expect(partOf(now, axis)).toBe(1);
});

test('pieces that would look like one become one', () => {
  const axis: Stretch = { from: 0, to: 1000 * MINUTE };
  const spans = [0, 1, 50].map((minute) => ({ from: minute * MINUTE, to: minute * MINUTE }));
  expect(pieces(spans, axis, 1000)).toEqual([{ from: 0, to: MINUTE }, { from: 50 * MINUTE, to: 50 * MINUTE }]);
  expect(pieces(spans, axis, 10_000)).toHaveLength(3);
});

test('there is room for every label, from an afternoon to a year', () => {
  for (const [range, from] of [['today', at(25)], ['week', at(19)], ['all', at(1)], ['all', at(-400)]] as const) {
    const axis = { from, to: now };
    const width = widthOf(range, axis);
    const ticks = ticksOf(axis, width);
    expect(ticks[0]).toEqual({ at: from, isDay: true });
    expect(width).toBeLessThanOrEqual(30_000);
    const places = ticks.map((tick) => partOf(tick.at, axis) * width);
    places.slice(1).forEach((place, index) => expect(place - places[index]!).toBeGreaterThan(70));
  }
  const hours = ticksOf({ from: at(25), to: at(25, 12) }, 1000).map((tick) => (tick.at - at(25)) / HOUR);
  expect(hours).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
});
