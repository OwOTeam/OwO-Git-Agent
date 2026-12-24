import { describe, expect, it } from 'vitest';
import type { DiffLine, Hunk } from '../src/api/types';
import { align } from '../src/lib/align';
import { comparePages, nameOf, pairPages, plainText } from '../src/lib/drawio/compare';
import { readStyle, type Cell, type Page } from '../src/lib/drawio/read';
import { formatOf, hasSource, mimeOf } from '../src/lib/formats';
import { currentLines, offsetOf, toLines } from '../src/lib/hunks';
import { resolvePath } from '../src/lib/markdown';
import { changedRanges } from '../src/lib/words';

const shape = (rows: ReturnType<typeof align<string>>) =>
  rows.map((row) => `${row.type[0]}:${row.before ?? ''}|${row.after ?? ''}`).join(' ');
const letters = (text: string) => [...text];

describe('align', () => {
  it('lets equal items meet and pairs what was replaced', () => {
    const lines = (one: string, two: string) => shape(align(letters(one), letters(two), (item) => item));
    expect(lines('abc', 'abc')).toBe('s:a|a s:b|b s:c|c');
    expect(lines('abc', 'axc')).toBe('s:a|a c:b|x s:c|c');
    expect(lines('ac', 'abc')).toBe('s:a|a a:|b s:c|c');
    expect(lines('abcd', 'xbyd')).toBe('c:a|x s:b|b c:c|y s:d|d');
    expect(lines('', 'a')).toBe('a:|a');
    expect(lines('ab', '')).toBe('r:a| r:b|');
  });

  it('never loses or repeats an item', () => {
    const pieces = ['aabbab', 'babaab', 'bbbb', 'abcabc', ''];
    for (const one of pieces) {
      for (const two of pieces) {
        const rows = align(letters(one), letters(two), (item) => item);
        expect(rows.map((row) => row.before ?? '').join('')).toBe(one);
        expect(rows.map((row) => row.after ?? '').join('')).toBe(two);
      }
    }
  });
});

describe('changedRanges', () => {
  const words = (before: string, after: string) => {
    const found = changedRanges(before, after);
    const cut = (text: string, ranges: [number, number][] = []) => ranges.map(([from, to]) => text.slice(from, to));
    return found && [cut(before, found.before), cut(after, found.after)];
  };

  it('finds single words, also in Chinese', () => {
    expect(words('listens on port 7421 here', 'listens on port 8080 here')).toEqual([['7421'], ['8080']]);
    expect(words('服务默认监听本机端口', '服务默认监听远程端口')).toEqual([['本机'], ['远程']]);
  });

  it('gives up when hardly anything is the same', () => {
    expect(words('one two three', 'something else entirely')).toBeNull();
  });
});

describe('formats', () => {
  it('knows what a file can be shown as', () => {
    expect(formatOf('docs/README.md')).toBe('markdown');
    expect(formatOf('a/Plan.DrawIO.svg')).toBe('diagram');
    expect(formatOf('a.b/logo.svg')).toBe('svg');
    expect(formatOf('src/main.rs')).toBeNull();
    expect(formatOf('md')).toBeNull();
    expect([hasSource('a.svg'), hasSource('a.png'), hasSource('a.drawio.png')]).toEqual([true, false, false]);
  });

  it('never calls anything a page', () => {
    for (const file of ['index.html', 'a.xhtml', 'a.xml', 'a.js']) expect(mimeOf(file)).toBe('application/octet-stream');
    expect(mimeOf('a.md')).toBe('text/plain');
  });
});

describe('editing', () => {
  const line = (kind: DiffLine['kind'], new_no: number | null, text: string): DiffLine => ({ kind, old_no: null, new_no, text });
  const hunk = {
    lines: [
      line('context', 7, 'one'),
      line('removed', null, 'old'),
      line('added', 8, 'new'),
      line('context', 9, ''),
      line('no_newline', null, ''),
    ],
  } as Hunk;

  it('takes the lines that are in the file now', () => {
    expect(currentLines(hunk)).toEqual({ first: 7, lines: ['one', 'new', ''] });
    expect(currentLines({ lines: [line('removed', null, 'x')] } as unknown as Hunk)).toEqual({ first: 1, lines: [] });
    expect(offsetOf(hunk, 2)).toBe('one\n'.length);
  });

  it('tells no line from an empty one', () => {
    expect(toLines('')).toEqual([]);
    expect(toLines('\n')).toEqual(['', '']);
  });
});

describe('resolvePath', () => {
  it('stays inside the project', () => {
    expect(resolvePath('docs/guide.md', '../img/a%20b.png?raw=1')).toBe('img/a b.png');
    expect(resolvePath('docs/guide.md', './a.png')).toBe('docs/a.png');
    expect(resolvePath('docs/guide.md', '/a.png')).toBe('a.png');
    expect(resolvePath('docs/guide.md', '../../a.png')).toBeNull();
    expect(resolvePath('a.md', '100%.png')).toBe('100%.png');
  });
});

describe('diagrams', () => {
  const cell = (id: string, more: Partial<Cell> = {}): Cell => ({
    id,
    parent: '1',
    kind: 'vertex',
    label: id,
    style: {},
    source: null,
    target: null,
    box: { x: 0, y: 0, width: 10, height: 10 },
    relative: false,
    points: [],
    sourcePoint: null,
    targetPoint: null,
    offset: null,
    hidden: false,
    collapsed: false,
    ...more,
  });
  const page = (cells: Cell[], id = 'p', name = 'Page'): Page => ({ id, name, background: null, cells });

  it('says what is different about a shape', () => {
    const before = page([cell('a'), cell('b'), cell('c', { style: readStyle('html=1;rounded=1') })]);
    const after = page([
      cell('a', { box: { x: 5, y: 0, width: 10, height: 20 } }),
      cell('b', { label: '<b>b</b>' }),
      cell('c', { style: readStyle('rounded=1;html=1;') }),
    ]);
    const found = comparePages({ before, after }).map((change) => [change.id, change.aspects]);
    // The order in a style means nothing.
    expect(found).toEqual([
      ['a', ['position', 'size']],
      ['b', ['look']],
    ]);
  });

  it('leaves out layers that only came with a page', () => {
    const layer = cell('1', { parent: '0', kind: 'layer', label: '' });
    expect(comparePages({ before: page([]), after: page([layer]) })).toEqual([]);
  });

  it('pairs pages by id, then by name, and keeps the rest', () => {
    const before = [page([], 'x', 'One'), page([], '', 'Two'), page([], 'z', 'Gone')];
    const after = [page([], 'x', 'Renamed'), page([], '', 'Two'), page([], 'n', 'New')];
    const names = pairPages(before, after).map((pair) => [pair.before?.name, pair.after?.name]);
    expect(names).toEqual([['One', 'Renamed'], ['Two', 'Two'], [undefined, 'New'], ['Gone', undefined]]);
  });

  it('names lines after what they connect', () => {
    const line = cell('l', { kind: 'edge', label: '', source: 'a', target: 'b' });
    const all = page([cell('a', { label: 'A&nbsp;&amp;<br>B' }), cell('b', { label: '' }), line]);
    expect(nameOf(line, all)).toBe('A & B → …');
    expect(plainText('1 &lt; 2')).toBe('1 < 2');
  });
});
