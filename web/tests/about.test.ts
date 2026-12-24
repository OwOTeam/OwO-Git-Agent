import { expect, test } from 'vitest';
import list from '../src/lib/third-party.json';
import { STACK } from '../src/logic/about';

test('every component says where it is from and how it may be used', () => {
  const all = [...list.direct, ...list.indirect];
  expect(all.length).toBeGreaterThan(300);
  for (const { name, version, license, url } of all) {
    expect(version, name).toMatch(/^\d/);
    expect(license, name).not.toBe('');
    expect(new URL(url).protocol, name).toBe('https:');
  }
});

test('the versions in "Built with" are looked up and not typed in', () => {
  const known = new Set([...Object.keys(list.tools), ...list.direct.map((item) => item.name)]);
  const wanted = STACK.flatMap(({ items }) => items.flatMap(([, name]) => name ?? []));
  expect(wanted.filter((name) => !known.has(name))).toEqual([]);
});
