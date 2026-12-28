import { expect, test } from 'vitest';
import { bend, shapeOf } from '../src/lib/glassShape';

test('a menu begins as the shape of its button', () => {
  const button = { left: 100, top: 40, width: 80, height: 36 };
  // Below the button, with the right edges in line: the button is above the menu, so that side is negative.
  expect(shapeOf({ left: 0, top: 84, width: 180, height: 120 }, button)).toBe('inset(-44px 0px 128px 100px round 18px)');
  expect(shapeOf({ left: 92, top: 32, width: 352, height: 300 }, button)).toBe('inset(8px 264px 256px 8px round 18px)');
});

test('only the edge of glass bends what is behind it', () => {
  const at = (x: number, y: number) => bend(x, y, 200, 44, 22);
  expect(at(100, 22).map(Math.abs)).toEqual([0, 0]);
  // To the outside, and the same on both sides.
  const [, top] = at(100, 0.5);
  const [, bottom] = at(100, 43.5);
  expect(top).toBeLessThan(-0.5);
  expect(bottom).toBeCloseTo(-top);
  const [left] = at(0.5, 22);
  expect(left).toBeLessThan(-0.5);
  for (const part of at(3, 3)) expect(Math.abs(part)).toBeLessThanOrEqual(1);
});
