import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { LETTERS } from '../src/parts/letters';

const readme = readFileSync(new URL('../../README.md', import.meta.url), 'utf8');

test('the file status table documents the same marks as the file tree', () => {
  const table = readme.split('| 标记 | 含义 |')[1]?.split('\n\n')[0] ?? '';
  const marks = [...table.matchAll(/^\| `([A-Z])` \| /gm)].map(([, mark]) => mark);
  expect(marks.sort()).toEqual(Object.values(LETTERS).sort());
});
