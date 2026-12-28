import { expect, test, vi } from 'vitest';
import type { FileChange, Hunk } from '../src/api/types';
import { translate, type Translate } from '../src/i18n';
import { changedLines, commitItem, countParts, discardItem, partialPaths } from '../src/logic/changeLists';
import { draftOf, needsReview } from '../src/logic/writer';

// The file menu also loads the browser-only onboarding guide.
vi.mock('../src/logic/menus', () => ({}));

const t: Translate = (key, values) => translate('en', key, values);
const hunk: Hunk = {
  header: '@@ -24,7 +25,7 @@ tea23',
  fingerprint: 'one',
  lines: [
    { kind: 'context', old_no: 27, new_no: 28, text: 'tea26' },
    { kind: 'removed', old_no: 28, new_no: null, text: 'tea27 = 31.5' },
    { kind: 'added', old_no: null, new_no: 29, text: 'tea27 = 27.5' },
    { kind: 'no_newline', old_no: null, new_no: null, text: 'No newline' },
  ],
};

test('a hunk question names the old and new lines without the heading or surrounding lines', () => {
  const diff = changedLines('menu.ts', hunk);
  expect(diff.path).toBe('menu.ts');
  expect(diff.hunks).toEqual([{ ...hunk, header: '', lines: [
    { kind: 'removed', old_no: 28, new_no: null, text: 'tea27 = 31.5' },
    { kind: 'added', old_no: null, new_no: 29, text: 'tea27 = 27.5' },
  ] }]);
});

test('both lists and the commit and discard questions count only the same path', () => {
  const change = (path: string): FileChange => ({ path, kind: 'modified', old_path: null });
  const a = change('a/menu.ts');
  const b = change('b/menu.ts');
  expect(partialPaths({ staged: [a], unstaged: [b, a] })).toEqual([a]);
  const counts = { staged: 2, unstaged: 1 };
  expect(commitItem(t, a.path, counts)).toBe('a/menu.ts · Partially staged · Commit 2 parts, leave 1 part out');
  expect(discardItem(t, a.path, counts)).toBe('a/menu.ts · Discard 1 part, keep 2 parts staged');
  expect(discardItem(t, b.path)).toBe('b/menu.ts');
  const diff = { path: a.path, binary: false, truncated: false, hunks: [hunk, hunk], version: 'v' };
  expect(countParts(diff)).toBe(2);
  expect(countParts({ ...diff, binary: true })).toBeUndefined();
  expect(countParts({ ...diff, truncated: true })).toBeUndefined();
  expect(commitItem(t, a.path, {})).toContain('unconfirmed');
});

test('undoing AI text requires review even for a hand-edited blank or trailing space', () => {
  const original = { before: 'draft', written: 'AI' };
  expect(needsReview(original, 'AI')).toBe(false);
  for (const text of ['AI ', 'edited', '']) expect(needsReview(original, text)).toBe(true);
});

test('merge messages cannot fill a later commit or a merge on another head', () => {
  const merge = { head: 'a', operation: { kind: 'merge' } };
  expect(draftOf('p', merge)).not.toBe(draftOf('p', { ...merge, operation: null }));
  expect(draftOf('p', merge)).not.toBe(draftOf('p', { ...merge, head: 'b' }));
});
