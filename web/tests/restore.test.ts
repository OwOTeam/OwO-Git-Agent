import { expect, test } from 'vitest';
import type { FileChange, Operation } from '../src/api/types';
import { mayDropResolved } from '../src/logic/restore';

const file = (path: string): FileChange => ({ path, kind: 'modified', old_path: null });
const op = (kind: Operation['kind'], step: number | null): Operation => ({ kind, branch: 'topic', step, total: step === null ? null : 3 });

test('abort only warns about lost conflict resolutions when earlier work exists', () => {
  expect(mayDropResolved({ operation: op('merge', null), staged: [], unstaged: [] })).toBe(false);
  expect(mayDropResolved({ operation: op('rebase', 1), staged: [], unstaged: [] })).toBe(false);
  expect(mayDropResolved({ operation: op('rebase', 2), staged: [], unstaged: [] })).toBe(true);
  expect(mayDropResolved({ operation: op('merge', null), staged: [file('a.txt')], unstaged: [] })).toBe(true);
  expect(mayDropResolved({ operation: op('merge', null), staged: [], unstaged: [file('a.txt')] })).toBe(true);
});
