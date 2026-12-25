import { describe, expect, it } from 'vitest';
import { covered, freePlace } from '../src/lib/freePlace';

const room = { left: 0, top: 0, width: 1000, height: 600 };
const corner = { left: 600, top: 500, width: 400, height: 100 };
const button = { width: 100, height: 40, weight: 100 };

describe('the place of a message', () => {
  it('stays where it is while nothing is in the way', () => {
    expect(freePlace(corner, room, [])).toEqual(corner);
    expect(freePlace(corner, room, [{ ...button, left: 0, top: 0 }])).toEqual(corner);
  });

  it('goes to the nearest place that covers nothing', () => {
    const things = [{ ...button, left: 850, top: 550 }];
    const place = freePlace(corner, room, things);
    expect(covered(place, things)).toBe(0);
    expect(place.left).toBe(600);
    expect(place.top).toBeGreaterThan(350);
  });

  it('would rather cover rows of a list than a button', () => {
    const rows = Array.from({ length: 15 }, (_, row) => ({ left: 0, top: row * 40, width: 1000, height: 40, weight: 1 }));
    const things = [...rows, { ...button, left: 850, top: 550 }];
    expect(covered(freePlace(corner, room, things), things)).toBeLessThan(100);
  });

  it('stays on the screen when it is higher than that', () => {
    const high = { ...corner, top: 0, height: 900 };
    expect(freePlace(high, room, [{ ...button, left: 850, top: 0 }]).top).toBe(0);
  });
});
