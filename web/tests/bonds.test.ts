import { expect, test } from 'vitest';
import type { Card, WorkActor, WorkBond } from '../src/api/types';
import { drawnOf, otherOf } from '../src/lib/bonds';
import { routes, type Box, type Route } from '../src/lib/routes';
import { sharedOf } from '../src/lib/shared';
import { spread, type Place } from '../src/lib/spread';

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
const between = (...pairs: [Box, Box][]) => pairs.map((ends) => ({ ends, button: true }));
/** Whether a button of 24 pixels is on a box. */
const isOn = ({ x, y }: Route['at'], one: Box) => x + 12 > one.x && x - 12 < one.x + one.width && y + 12 > one.y && y - 12 < one.y + one.height;

test('lines in one column go around each other, and their buttons touch nothing', () => {
  const [a, b, c, d] = [box(0, 0), box(0, 100), box(0, 200), box(0, 300)] as [Box, Box, Box, Box];
  const next = box(336, 150);
  const found = routes(between([a, d], [b, c], [c, d], [a, b]), [a, b, c, d, next], 'tree');
  // The long one around the short one.
  expect(found[0]!.at.x).toBeGreaterThan(found[1]!.at.x);
  for (const { at } of found) for (const one of [a, b, c, d, next]) expect(isOn(at, one)).toBe(false);
  found.forEach((one, at) => {
    for (const other of found.slice(at + 1)) expect(Math.hypot(one.at.x - other.at.x, one.at.y - other.at.y)).toBeGreaterThan(24);
  });
});

test('a button gives way to a box that its line runs below', () => {
  const [left, middle, right] = [box(0, 0), box(400, 0), box(800, 0)];
  for (const manner of ['columns', 'free'] as const) {
    const [found] = routes(between([left, right]), [left, middle, right], manner);
    for (const one of [left, middle, right]) expect(isOn(found!.at, one)).toBe(false);
  }
});

const distance = (one: Place, other: Place) => Math.hypot(one.x - other.x, one.y - other.y);

test('free boxes never lie on each other, and the same ones always give the same picture', () => {
  const links: [number, number][] = Array.from({ length: 30 }, (_, at) => [at, (at * 7) % 40]);
  const places = spread(40, links);
  expect(spread(40, links)).toEqual(places);
  expect(Math.min(...places.flatMap(({ x, y }) => [x, y]))).toBe(0);
  places.forEach((one, at) => {
    for (const other of places.slice(at + 1)) expect(Math.max(Math.abs(one.x - other.x), Math.abs(one.y - other.y))).toBeGreaterThan(0.99);
  });
  expect(spread(1, [])).toEqual([{ x: 0, y: 0 }]);
  expect(spread(0, [])).toEqual([]);
});

test('a few of them are seen without scrolling, and many are not scattered', () => {
  const size = (places: Place[]) => [Math.max(...places.map(({ x }) => x)) + 1, Math.max(...places.map(({ y }) => y)) + 1];
  // A window of 1360 by 900 has room for not quite four by four.
  for (const side of size(spread(5, [[0, 1], [0, 2], [1, 2]]))) expect(side).toBeLessThan(3.7);
  for (const side of size(spread(40, []))) expect(side).toBeLessThan(12);
});

test('connected ones come together', () => {
  // Two groups of four that have nothing in common.
  const group = (first: number): [number, number][] => [0, 1, 2].flatMap((a) => [a + 1, a + 2, a + 3].filter((b) => b < 4).map((b): [number, number] => [first + a * 2, first + b * 2]));
  const places = spread(8, [...group(0), ...group(1)]);
  const far = (pairs: [number, number][]) => pairs.reduce((sum, [a, b]) => sum + distance(places[a]!, places[b]!), 0) / pairs.length;
  const apart = [0, 2, 4, 6].flatMap((a) => [1, 3, 5, 7].map((b): [number, number] => [a, b]));
  expect(far([...group(0), ...group(1)])).toBeLessThan(far(apart) * 0.75);
});

const person = (name: string) => ({ ...id(name), before: [], parent: null }) as unknown as WorkActor;
const card = (name: string, origin: Card['origin'], ...workers: [talk: string | null, claimed: boolean][]) =>
  ({ id: name, origin, workers: workers.map(([talk, claimed]) => ({ agent: 'claude', talk, claimed })) }) as Card;

test('what connects conversations stands near them: tasks first, then branches, then files', () => {
  const actors = ['a', 'b', 'c'].map(person);
  const cards = [
    card('own', 'talk', ['a', false]),
    card('given', 'file', ['c', true]),
    card('both', 'talk', ['a', false], ['b', true]),
    card('waiting', 'file', [null, true]),
    card('gone', 'file', ['z', true]),
  ];
  const bonds = [
    bond('a', 'b', { clash: true, files: ['x.rs'], branch: 'main' }),
    bond('b', 'c', { files: [], apart: ['x.rs', 'y.rs'], branch: 'login' }),
  ];
  const found = sharedOf(bonds, cards, actors).map(({ kind, id: name, talks, clashing }) => `${kind} ${name} ${talks.length} ${clashing.length}`);
  expect(found).toEqual(['card both 2 0', 'card given 1 0', 'branch main 2 0', 'branch login 2 0', 'file x.rs 3 2', 'file y.rs 2 0']);
});
