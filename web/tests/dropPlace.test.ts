import { describe, expect, it } from 'vitest';
import { gapAt, isSamePlace, stepFrom, type Box } from '../src/lib/dropPlace';

const box = (id: string, left: number, top: number): Box => ({ id, left, top, right: left + 100, bottom: top + 40 });
const column = [box('a', 0, 0), box('b', 0, 50), box('c', 0, 100)];

describe('the gap for a card that is let go', () => {
  it('is above or below the nearest card of a column', () => {
    expect(gapAt(column, 50, 5)).toEqual({ before: 'a' });
    expect(gapAt(column, 50, 35)).toEqual({ before: 'b' });
    expect(gapAt(column, 50, 55)).toEqual({ before: 'b' });
    expect(gapAt(column, 50, 400)).toEqual({ after: 'c' });
    expect(gapAt([], 50, 5)).toBeNull();
  });

  it('is left or right of a card where they stand side by side', () => {
    const row = [box('a', 0, 0), box('b', 110, 0), box('c', 0, 50)];
    expect(gapAt(row, 20, 35)).toEqual({ before: 'a' });
    expect(gapAt(row, 90, 5)).toEqual({ before: 'b' });
    expect(gapAt(row, 200, 5)).toEqual({ before: 'c' });
    expect(gapAt(row, 90, 80)).toEqual({ after: 'c' });
  });

  it('is no move beside its own place', () => {
    const order = ['a', 'b', 'c'];
    expect(isSamePlace(order, 'a', { before: 'b' })).toBe(true);
    expect(isSamePlace(order, 'a', { before: 'c' })).toBe(false);
    expect(isSamePlace(order, 'c', { after: 'b' })).toBe(true);
    expect(isSamePlace(order, 'b', { after: 'c' })).toBe(false);
    expect(isSamePlace(order, 'x', { before: 'a' })).toBe(false);
  });
});

it('steps up and down until the end', () => {
  const order = ['a', 'b', 'c'];
  expect(stepFrom(order, 'b', -1)).toEqual({ before: 'a' });
  expect(stepFrom(order, 'b', 1)).toEqual({ after: 'c' });
  expect(stepFrom(order, 'a', -1)).toBeNull();
  expect(stepFrom(order, 'c', 1)).toBeNull();
  expect(stepFrom(order, 'x', 1)).toBeNull();
});
