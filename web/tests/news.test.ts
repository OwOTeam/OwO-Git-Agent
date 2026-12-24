import { describe, expect, it } from 'vitest';
import type { Run, Summary } from '../src/api/types';
import { freshCommits, freshFailures, waitingFor } from '../src/lib/news';

const project = (id: string, behind: number, more: Partial<Summary> = {}) =>
  ({ id, behind, conflicts: 0, error: null, leaks: { urgent: 0, pressing: 0, due: false }, ...more }) as Summary;
const run = (id: number, state: Run['state']) => ({ id, state }) as Run;

describe('news', () => {
  it('tells only what is new since the last look', () => {
    expect(freshCommits(null, [project('a', 5)])).toEqual([]);
    const before = new Map([
      ['a', 1],
      ['b', 2],
    ]);
    // `b` was pulled, `c` has just been added.
    expect(freshCommits(before, [project('a', 3), project('b', 0), project('c', 9)])).toEqual([{ id: 'a', count: 3 }]);
  });

  it('counts projects that need a person', () => {
    const list = [
      project('a', 1),
      project('b', 0),
      project('c', 0, { conflicts: 2 }),
      project('d', 4, { error: 'folder_missing' }),
      project('e', 0, { leaks: { urgent: 1, pressing: 0, due: false } }),
    ];
    expect(waitingFor(list)).toBe(3);
  });

  it('reports a failure only if it happened meanwhile', () => {
    const runs = [run(1, 'failed'), run(2, 'failed'), run(3, 'passed'), run(4, 'running')];
    expect(freshFailures(new Set([2, 3, 4]), runs).map((item) => item.id)).toEqual([2]);
  });
});
