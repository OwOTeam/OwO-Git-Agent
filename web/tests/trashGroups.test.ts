import { expect, test } from 'vitest';
import type { Trashed } from '../src/api/types';
import { trashGroups } from '../src/logic/boardTrash';

const item = (talk: string, cause: Trashed['cause']): Trashed => ({
  agent: 'claude',
  talk,
  title: talk,
  opening: '',
  cause,
  at: '2026-12-25T10:00:00Z',
  bytes: 1,
  files: [{ talk, bytes: 1 }],
  alone: false,
});

test('what the user put into the trash stands apart from what the rules did', () => {
  const groups = trashGroups([item('a', 'copy'), item('b', 'moved'), item('c', 'limit'), item('d', 'moved')]);
  expect(groups.map(({ by, items }) => [by, items.map(({ talk }) => talk).join('')])).toEqual([
    ['user', 'bd'],
    ['rules', 'ac'],
  ]);
  // A group without anything is not there at all.
  expect(trashGroups([item('a', 'copy')]).map(({ by }) => by)).toEqual(['rules']);
  expect(trashGroups([])).toEqual([]);
});
