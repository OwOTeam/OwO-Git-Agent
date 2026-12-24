import { describe, expect, it } from 'vitest';
import type { ArchiveEntry } from '../src/api/types';
import { compareArchives, worthListing } from '../src/lib/archive';
import { formatOf } from '../src/lib/formats';
import { plainText, textDiff } from '../src/lib/textDiff';

const file = (path: string, checksum: string | null, size = 3): ArchiveEntry => ({
  path,
  size,
  folder: false,
  locked: checksum === null,
  checksum,
});
const folder = (path: string): ArchiveEntry => ({ path, size: 0, folder: true, locked: false, checksum: '00000000' });

describe('compareArchives', () => {
  const types = (old: ArchiveEntry[], fresh: ArchiveEntry[]) =>
    compareArchives(old, fresh).map(
      (row) => `${row.type} ${row.path}${row.type === 'moved' ? ` < ${row.before!.path}` : ''}`,
    );

  it('finds what came, went, changed and moved', () => {
    const old = [file('a', '1'), file('b', '2'), file('src/main.rs', '3'), file('old', '4')];
    const fresh = [file('a', '1'), file('b', '5'), file('lib/main.rs', '3'), file('new', '6')];
    expect(types(old, fresh)).toEqual([
      'same a',
      'changed b',
      'moved lib/main.rs < src/main.rs',
      'added new',
      'removed old',
    ]);
  });

  it('does not claim what only the password would tell', () => {
    expect(types([file('a', null)], [file('a', '1')])).toEqual(['unknown a']);
    expect(types([file('a', null)], [file('a', null, 4)])).toEqual(['changed a']);
    // Neither do two locked files count as moved.
    expect(types([file('a', null)], [file('b', null)])).toEqual(['removed a', 'added b']);
  });

  it('does not take empty files for moved ones, and pairs copies one by one', () => {
    expect(types([file('a', '0', 0)], [file('b', '0', 0)])).toEqual(['removed a', 'added b']);
    expect(types([file('a', '1'), file('b', '1')], [file('c', '1')])).toEqual(['removed b', 'moved c < a']);
  });

  it('lists only folders that are empty, and the last of several with one name', () => {
    const entries = [folder('src'), folder('src/deep'), file('src/deep/a', '1'), folder('empty')];
    expect(worthListing(entries).map((entry) => entry.path)).toEqual(['src/deep/a', 'empty']);
    expect(types([file('a', '1')], [file('a', '9'), file('a', '1')])).toEqual(['same a']);
  });
});

describe('textDiff', () => {
  const show = (before: string, after: string) =>
    textDiff('a.txt', before, after).hunks.map((hunk) => [
      hunk.header,
      ...hunk.lines.map((line) => ({ context: ' ', added: '+', removed: '-', no_newline: '' })[line.kind] + line.text),
    ]);

  it('shows what changed with some lines around, like Git', () => {
    const lines = Array.from({ length: 20 }, (_, at) => `line ${at + 1}`);
    const fresh = lines.with(1, 'second').with(17, 'other');
    expect(show(lines.join('\n') + '\n', fresh.join('\n') + '\n')).toEqual([
      ['@@ -1,5 +1,5 @@', ' line 1', '-line 2', '+second', ' line 3', ' line 4', ' line 5'],
      ['@@ -15,6 +15,6 @@', ' line 15', ' line 16', ' line 17', '-line 18', '+other', ' line 19', ' line 20'],
    ]);
  });

  it('puts all lines that went above those that came', () => {
    expect(show('a\nb\nc\n', 'x\ny\nc\n')).toEqual([['@@ -1,3 +1,3 @@', '-a', '-b', '+x', '+y', ' c']]);
    expect(show('', 'x\n')).toEqual([['@@ -0,0 +1,1 @@', '+x']]);
  });

  it('shows a single text without marks and has an end', () => {
    const { hunks } = plainText('a.txt', 'one\ntwo\n');
    expect(hunks[0]!.lines).toEqual([
      { kind: 'context', text: 'one', old_no: null, new_no: 1 },
      { kind: 'context', text: 'two', old_no: null, new_no: 2 },
    ]);
    expect(plainText('a.txt', 'x\n'.repeat(7000))).toMatchObject({ truncated: true });
    expect(textDiff('a.txt', '', 'x\n'.repeat(7000)).hunks[0]!.lines).toHaveLength(6000);
  });
});

it('knows archives, but not Office files, by their name', () => {
  const names = ['a.zip', 'a.tar.gz', 'b.7z', 'x.jar', 'notes.txt.gz', 'a.docx', 'plan.drawio'];
  expect(names.map(formatOf)).toEqual(['archive', 'archive', 'archive', 'archive', 'archive', 'word', 'diagram']);
});
