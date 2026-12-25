import { expect, test } from 'vitest';
import type { WorkActor, WorkBond } from '../src/api/types';
import { drawnOf, otherOf } from '../src/lib/bonds';
import { routes, type Box } from '../src/lib/routes';

const id = (name: string) => ({ agent: 'claude' as const, id: name });
const bond = (one: string, other: string, more: Partial<WorkBond> = {}): WorkBond => ({
  between: [id(one), id(other)],
  clash: false,
  files: ['a.rs'],
  apart: [],
  branch: null,
  cards: [],
  ...more,
});
const ends = (bonds: WorkBond[]) => bonds.map(({ between: [one, other] }) => one.id + other.id);

test('a bond leads to the other one', () => {
  expect(otherOf(bond('a', 'b'), id('a'))).toEqual(id('b'));
  expect(otherOf(bond('a', 'b'), id('b'))).toEqual(id('a'));
  expect(otherOf(bond('a', 'b'), { agent: 'codex', id: 'a' })).toBeNull();
});

test('a map draws three lines to one conversation, and every clash', () => {
  const bonds = [bond('a', 'z', { clash: true }), bond('a', 'b'), bond('a', 'c'), bond('a', 'd'), bond('a', 'e'), bond('d', 'e')];
  expect(ends(drawnOf(bonds, []))).toEqual(['az', 'ab', 'ac', 'ad', 'de']);
});

test('no dashed line is drawn beside a solid one', () => {
  const child = { ...id('b'), parent: { actor: 'a', how: 'instructions' } } as WorkActor;
  expect(drawnOf([bond('a', 'b'), bond('b', 'a')], [child])).toEqual([]);
  expect(drawnOf([bond('a', 'b', { clash: true })], [child])).toHaveLength(1);
});

const box = (x: number, y: number): Box => ({ x, y, width: 240, height: 80 });

test('lines in one column go around each other, and their buttons do not touch', () => {
  const [a, b, c, d] = [box(0, 0), box(0, 100), box(0, 200), box(0, 300)] as [Box, Box, Box, Box];
  const found = routes([[a, d], [b, c], [c, d], [a, b]], 96);
  // The long one around the short ones, with room for the buttons.
  expect(found[1]!.at.x).toBeCloseTo(258);
  expect(found[0]!.at.x).toBeGreaterThan(found[1]!.at.x + 24);
  for (const { at } of found) {
    expect(at.x).toBeGreaterThanOrEqual(240 + 12);
    expect(at.x + 12).toBeLessThanOrEqual(240 + 96);
  }
  for (const [at, one] of found.entries()) {
    for (const other of found.slice(at + 1)) expect(Math.hypot(one.at.x - other.at.x, one.at.y - other.at.y)).toBeGreaterThan(24);
  }
});

test('a line to another column keeps its button in the first gap', () => {
  const near = routes([[box(336, 50), box(0, 0)]], 96)[0]!;
  expect([near.at.x > 252, near.at.x < 324]).toEqual([true, true]);
  const far = routes([[box(0, 0), box(1008, 300)]], 96)[0]!;
  expect([far.at.x > 252, far.at.x < 324]).toEqual([true, true]);
});
