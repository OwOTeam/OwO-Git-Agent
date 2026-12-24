import { expect, test } from 'vitest';
import type { HistoryPicture, Rehearsal } from '../src/api/types';
import { dotKeys, isStill, outcome, readNames } from '../src/lib/rehearsal';

const picture = (dots: [id: string, from?: string][], pointers: Record<string, string> = {}, branch = 'topic'): HistoryPicture => ({
  dots: dots.map(([id, from]) => ({ id, parents: [], subject: id, from: from ?? null })),
  pointers: Object.entries(pointers).map(([name, commit]) => ({ name, commit })),
  head: dots[0]?.[0] ?? null,
  branch,
  unstaged: [],
  staged: [],
});
const rehearsal = (before: HistoryPicture, after: HistoryPicture): Rehearsal => ({ before, after, files: [], conflicts: [], fails: null, unknown: null, secrets: null });

test('a rebase moves commits, and nothing is new or gone', () => {
  const shown = rehearsal(picture([['m'], ['t2'], ['t1'], ['base']]), picture([['n2', 't2'], ['n1', 't1'], ['m'], ['base']]));
  expect(outcome(shown)).toEqual({ added: [], moved: ['t2', 't1'], gone: [], unstashed: false });
  // The new version is followed under the name of the old one.
  expect(dotKeys(shown.after).get('n2')).toBe('t2');
});

test('a picked commit is a copy, because the original stays', () => {
  const shown = rehearsal(picture([['x'], ['a']]), picture([['c', 'x'], ['x'], ['a']]));
  expect(outcome(shown)).toEqual({ added: ['c'], moved: [], gone: [], unstashed: false });
  expect(dotKeys(shown.after).get('c')).toBe('c');
});

test('a reset leaves commits without a branch', () => {
  const shown = rehearsal(picture([['b'], ['a']]), picture([['a']]));
  expect(outcome(shown).gone).toEqual(['b']);
  expect(isStill(shown)).toBe(false);
  expect(isStill(rehearsal(shown.before, shown.before))).toBe(true);
});

test('a stash that is brought back is not a lost commit', () => {
  const before = picture([['s'], ['a']], { 'refs/heads/topic': 'a', 'refs/stash': 's' });
  expect(outcome(rehearsal(before, picture([['a']], { 'refs/heads/topic': 'a' })))).toEqual({ added: [], moved: [], gone: [], unstashed: true });
  expect(outcome(rehearsal(before, before)).unstashed).toBe(false);
});

test('names are said as people say them', () => {
  const names = readNames(
    picture([['a']], { 'refs/heads/topic': 'a', 'refs/remotes/origin/main': 'a', 'refs/remotes/origin/HEAD': 'a', 'refs/tags/v1': 'a', 'refs/stash': 'a' }),
  );
  expect(names.map((name) => `${name.kind} ${name.name}${name.current ? ' *' : ''}`)).toEqual(['branch topic *', 'remote origin/main', 'tag v1', 'stash stash']);
});
