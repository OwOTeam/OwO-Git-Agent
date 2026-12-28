import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { LETTERS } from '../src/parts/letters';

const design = readFileSync(new URL('../../docs/DESIGN.md', import.meta.url), 'utf8');

test('the file status table documents the same marks as the file tree', () => {
  const table = design.split('| 标记 | 含义 |')[1]?.split('\n\n')[0] ?? '';
  const marks = [...table.matchAll(/^\| `([A-Z])` \| /gm)].map(([, mark]) => mark);
  expect(marks.sort()).toEqual(Object.values(LETTERS).sort());
});
