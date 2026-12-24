import { describe, expect, it } from 'vitest';
import { fitted, fitScale, pinched, settled, zoomed, type View } from '../src/lib/zoom';

const area = { x: 0, y: 60, width: 1000, height: 600 };
const photo = { width: 4000, height: 3000 };
const icon = { width: 16, height: 16 };

/** Which point of the picture lies under a point of the window. */
const under = (view: View, x: number, y: number) => [(x - view.x) / view.scale, (y - view.y) / view.scale];

describe('zoom', () => {
  it('shows the whole picture in the middle at first', () => {
    const view = fitted(photo, area);
    expect(view).toEqual({ scale: 0.2, x: 100, y: 60 });
    // A small picture is not blown up, but a drawing is.
    expect(fitted(icon, area)).toEqual({ scale: 1, x: 492, y: 352 });
    expect(fitScale(icon, area, true)).toBe(600 / 16);
  });

  it('keeps the place under the pointer', () => {
    const start = zoomed(fitted(photo, area), 4, { x: 500, y: 360 }, photo, area);
    const near = zoomed(start, 1.5, { x: 300, y: 200 }, photo, area);
    expect(near.scale).toBeCloseTo(1.2);
    const [x, y] = under(near, 300, 200);
    const [oldX, oldY] = under(start, 300, 200);
    expect(x).toBeCloseTo(oldX!);
    expect(y).toBeCloseTo(oldY!);
  });

  it('stops where there is nothing more to see', () => {
    const start = fitted(photo, area);
    expect(zoomed(start, 0.01, { x: 0, y: 0 }, photo, area)).toEqual(start);
    expect(zoomed(start, 1000, { x: 500, y: 300 }, photo, area).scale).toBe(8);
    // An icon may grow until it fills the window, and a drawing shrink to its own size.
    expect(zoomed(fitted(icon, area), 1000, { x: 500, y: 300 }, icon, area).scale).toBe(600 / 16);
    expect(zoomed(fitted(icon, area, true), 0.001, { x: 500, y: 300 }, icon, area).scale).toBe(1);
  });

  it('never leaves a gap beside a large picture', () => {
    const pulled = settled({ scale: 1, x: 500, y: 900 }, photo, area);
    expect(pulled).toEqual({ scale: 1, x: 0, y: 60 });
    expect(settled({ scale: 1, x: -9000, y: -9000 }, photo, area)).toEqual({ scale: 1, x: -3000, y: -2340 });
  });

  it('follows two fingers', () => {
    const start: View = { scale: 1, x: -1000, y: -1000 };
    const next = pinched(
      start,
      [{ x: 400, y: 300 }, { x: 600, y: 300 }],
      [{ x: 350, y: 350 }, { x: 750, y: 350 }],
      photo,
      area,
    );
    expect(next.scale).toBeCloseTo(2);
    // The middle of the fingers was on this place, and still is.
    const [x, y] = under(next, 550, 350);
    expect([x, y]).toEqual([1500, 1300]);
  });
});
