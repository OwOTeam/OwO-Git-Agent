import { describe, expect, it, vi } from 'vitest';
import { addDays, calendarDays, clock, dayForKey, daysShown, monthMarks, today } from '../src/lib/calendar';

const sum = { requests: 1, input: 10, cached: 0, output: 5, cost: 7, unpriced: 0 };
const on = (day: string, cost: number) => ({ ...sum, day, cost });
/** 2026-12-24 is a Thursday. */
const LAST = '2026-12-24';
const FIRST = addDays(LAST, 1 - daysShown(LAST));

describe('calendar', () => {
  it('has whole weeks from a Monday to today', () => {
    expect(FIRST).toBe('2025-12-22');
    const days = calendarDays({ from: FIRST, to: LAST, days: [] }, 'cost');
    expect(days).toHaveLength(52 * 7 + 4);
    expect(days[0]).toMatchObject({ day: FIRST, week: 0, weekday: 0, level: 0, sum: null });
    expect(days.at(-1)).toMatchObject({ day: LAST, week: 52, weekday: 3 });
    expect([daysShown('2026-12-21'), daysShown('2026-12-27')]).toEqual([365, 371]);
  });

  it('knows what day it is where the user is', () => {
    const late = Date.UTC(2026, 11, 24, 23, 30);
    expect([today(0, late), today(60, late), today(-480, late)]).toEqual(['2026-12-24', '2026-12-25', '2026-12-24']);
  });

  it('names the clock of the user, which is another one in summer', () => {
    vi.stubEnv('TZ', 'Europe/Berlin');
    vi.useFakeTimers();
    try {
      vi.setSystemTime(Date.UTC(2026, 11, 24));
      expect(clock()).toEqual({ offset: 60, zone: 'Europe/Berlin' });
      vi.setSystemTime(Date.UTC(2026, 6, 1));
      expect(clock()).toEqual({ offset: 120, zone: 'Europe/Berlin' });
    } finally {
      vi.useRealTimers();
      vi.unstubAllEnvs();
    }
  });

  it('compares days with each other, so that one expensive day does not hide the rest', () => {
    const days = [on('2026-12-20', 1), on('2026-12-21', 2), on('2026-12-22', 3), on('2026-12-23', 1000), on(LAST, 0)];
    const shown = calendarDays({ from: '2026-12-14', to: LAST, days }, 'cost');
    expect(shown.slice(-6).map((item) => item.level)).toEqual([0, 1, 2, 3, 4, 1]);
    // The only day with a cost is the one with the most.
    expect(calendarDays({ from: LAST, to: LAST, days: [on(LAST, 5)] }, 'cost')[0]).toMatchObject({ level: 4, value: 5 });
    expect(calendarDays({ from: LAST, to: LAST, days: [on(LAST, 5)] }, 'tokens')[0]!.value).toBe(15);
  });

  it('writes months where they begin and leaves out what has no room', () => {
    const marks = monthMarks(calendarDays({ from: FIRST, to: LAST, days: [] }, 'cost'));
    // The first days are the end of a December, with January right behind.
    expect(marks[0]).toMatchObject({ day: '2026-01-01', week: 1 });
    expect(marks).toHaveLength(12);
    for (const [at, mark] of marks.slice(1).entries()) expect(mark.week - marks[at]!.week).toBeGreaterThanOrEqual(3);
  });

  it('follows the arrow keys and stays inside', () => {
    const go = (key: string, at: string | null) => dayForKey(key, at, FIRST, LAST);
    expect(go('ArrowLeft', null)).toBe(LAST);
    expect(go('ArrowLeft', LAST)).toBe('2026-12-17');
    expect(go('ArrowUp', '2026-03-01')).toBe('2026-02-28');
    expect([go('ArrowDown', LAST), go('ArrowRight', '2026-12-20'), go('ArrowLeft', FIRST)]).toEqual([LAST, '2026-12-20', FIRST]);
    expect([go('Home', LAST), go('End', null), go('a', LAST)]).toEqual([FIRST, LAST, undefined]);
  });
});
