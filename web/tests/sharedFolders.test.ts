import { expect, test } from 'vitest';
import type { Shared } from '../src/lib/shared';
import { endsOf, foldShared, type FileBox } from '../src/lib/sharedFolders';

const file = (id: string, talks = ['a', 'b'], clashing: string[] = []): Shared => ({ kind: 'file', id, talks, clashing });
const many = (folder: string, count: number) => Array.from({ length: count }, (_, at) => file(`${folder}/${String(at).padStart(3, '0')}.ts`));
const said = (boxes: FileBox[]): string[] =>
  boxes.map((box) => (box.kind === 'folder' ? `${box.open ? '-' : '+'} ${box.name} ${box.files.length}` : box.id)).sort();

test('two files in one folder share a box, and a single one keeps its own', () => {
  const { inside, files } = foldShared([...many('web/src/board', 3), file('docs/deep/one.md'), file('README.md')], {});
  expect(said(inside)).toEqual(['+ web/src/board 3', 'README.md', 'docs/deep/one.md']);
  expect(files).toHaveLength(5);
  // Also if there is nothing else.
  expect(said(foldShared(many('web/src/board', 12), {}).inside)).toEqual(['+ web/src/board 12']);
});

test('the deepest folders give way first, until everything can be seen at once', () => {
  const parts = ['a', 'b', 'c', 'd', 'e', 'f'];
  const files = [...parts.flatMap((name) => many(`web/src/features/${name}`, 4)), ...parts.slice(0, 5).flatMap((name) => many(`crates/${name}`, 2))];
  const { inside } = foldShared(files, {});
  // Six folders of `features` became one. Those of `crates` lie less deep and stay.
  expect(said(inside)).toEqual(['+ crates/a 2', '+ crates/b 2', '+ crates/c 2', '+ crates/d 2', '+ crates/e 2', '+ web/src/features 24']);
  expect(foldShared(parts.flatMap((one) => parts.flatMap((two) => many(`${one}/${two}`, 6))), {}).inside.length).toBeLessThanOrEqual(8);
});

test('unfolds in place, and the lines follow', () => {
  const files = [...many('web/src', 2), ...many('web/src/parts', 3), ...many('web/src/lib', 2)];
  const open = foldShared(files, { 'web/src': true }).inside[0]!;
  expect(open.kind === 'folder' && said(open.inside)).toEqual(['+ lib 2', '+ parts 3', 'web/src/000.ts', 'web/src/001.ts']);
  expect(endsOf(foldShared(files, { 'web/src': true })).map(({ id }) => id).sort()).toEqual(['web/src/000.ts', 'web/src/001.ts', 'web/src/lib', 'web/src/parts']);
  expect(endsOf(foldShared(files, {})).map(({ id }) => id)).toEqual(['web/src']);
});

test('what was unfolded stays so when more files arrive', () => {
  const before = [...many('web/src/board', 3), ...many('web/src/files', 3)];
  const more = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'].flatMap((name) => many(`web/src/${name}`, 2));
  const folds = { 'web/src/board': true };
  expect(said(foldShared(before, folds).inside)).toEqual(['+ web/src/files 3', '- web/src/board 3']);
  // Without it, all of this would be one box by now.
  expect(said(foldShared([...before, ...more], {}).inside)).toEqual(['+ web/src 22']);
  expect(said(foldShared([...before, ...more], folds).inside)).toContain('- web/src/board 3');
  // Its files moved one folder down, and the row is still the same.
  expect(said(foldShared(many('web/src/board/map', 3), folds).inside)).toEqual(['- web/src/board/map 3']);
});

test('says what is clashed on, also in a long folder', () => {
  const files = [...many('bulk', 60), file('bulk/zz.ts', ['a', 'c'], ['a', 'c'])];
  const closed = foldShared(files, {}).inside[0]!;
  expect(closed).toMatchObject({ open: false, talks: ['a', 'b', 'c'], clashing: ['a', 'c'], clashes: [{ id: 'bulk/zz.ts' }] });
  const open = foldShared(files, { bulk: true }).inside[0]!;
  expect(open.kind === 'folder' && [open.inside.length, open.unshown]).toEqual([20, 41]);
  expect(open.kind === 'folder' && open.inside.map(({ id }) => id)).toContain('bulk/zz.ts');
});
