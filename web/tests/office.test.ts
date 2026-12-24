import { describe, expect, it } from 'vitest';
import { align } from '../src/lib/align';
import type { Block } from '../src/lib/blocks';
import { compareWorkbooks } from '../src/lib/office/compare';
import { join, type Section } from '../src/lib/office/content';
import { adapted, cellName, columnName, columnNumber, readCellName, shifted } from '../src/lib/office/formula';
import { write } from '../src/lib/office/numbers';
import { pairSlides } from '../src/lib/office/slides';
import { meaningOf, showNumber, type Sheet, type Value } from '../src/lib/office/workbook';
import { likeness } from '../src/lib/words';

describe('align with likeness', () => {
  const show = (before: string[], after: string[]) =>
    align(before, after, (item) => item, likeness).map((row) => `${row.type[0]}:${row.before ?? ''}|${row.after ?? ''}`);

  it('finds the successor although something new stands before it', () => {
    expect(show(['the red fox jumps'], ['all new', 'the blue fox jumps'])).toEqual(['a:|all new', 'c:the red fox jumps|the blue fox jumps']);
    expect(show(['the red fox jumps', 'old rest'], ['the blue fox jumps'])).toEqual(['c:the red fox jumps|the blue fox jumps', 'r:old rest|']);
  });

  it('stays exact in lists that are too long for the usual way', () => {
    const before = Array.from({ length: 5000 }, (_, at) => (at % 7 ? `line ${at}` : 'again'));
    const after = [...before];
    after.splice(10, 0, 'new');
    after.splice(4000, 1);
    after[2500] = 'other';
    const rows = align(before, after, (item) => item);
    const count = (type: string) => rows.filter((row) => row.type === type).length;
    expect([count('added'), count('removed'), count('changed')]).toEqual([1, 1, 1]);
  });
});

describe('formulas', () => {
  it('names columns as Excel does', () => {
    expect([0, 25, 26, 701, 702].map(columnName)).toEqual(['A', 'Z', 'AA', 'ZZ', 'AAA']);
    expect(['A', 'Z', 'AA', 'ZZ', 'AAA'].map(columnNumber)).toEqual([0, 25, 26, 701, 702]);
    expect(cellName(readCellName('BC12'))).toBe('BC12');
  });

  it('shifts what is relative and nothing else', () => {
    expect(shifted('A1+$B$2*C$3', 2, 1)).toBe('B3+$B$2*D$3');
    // Text, functions and names only look like cells.
    expect(shifted('IF(A1="B2",LOG10(5),TAXES2024,XYZ1)', 1, 0)).toBe('IF(A2="B2",LOG10(5),TAXES2024,XYZ1)');
    expect(shifted("'My Sheet'!A1+Data!B2", 1, 0)).toBe("'My Sheet'!A2+Data!B3");
  });

  it('tells the sheet in front of a cell', () => {
    const seen: (string | undefined)[] = [];
    adapted("A1+'It''s'!B2+Zahlen!C3", (_at, sheet) => {
      seen.push(sheet);
      return null;
    });
    expect(seen).toEqual([undefined, "It's", 'Zahlen']);
  });
});

describe('numbers', () => {
  it('knows what a format means', () => {
    const codes = ['General', '#,##0.00 "h"', '0.0%', 'yyyy\\-mm\\-dd', 'h:mm', 'dd/mm/yyyy hh:mm', '[Red]0.00', '[h]:mm', 'mmm yy'];
    expect(codes.map(meaningOf)).toEqual(['number', 'number', 'percent', 'date', 'time', 'moment', 'number', 'time', 'date']);
  });

  it('shows dates, shares and sums as people read them', () => {
    expect(showNumber(46000, 'date')).toBe('2025-12-09');
    expect(showNumber(1, 'date')).toBe('1900-01-01');
    expect(showNumber(46000.5, 'moment')).toBe('2025-12-09 12:00');
    expect(showNumber(0.75, 'time')).toBe('18:00');
    expect(showNumber(0.19, 'percent')).toBe('19%');
    expect(showNumber(0.1 + 0.2, 'number')).toBe('0.3');
  });

  it('counts lists in several ways', () => {
    expect([1, 4, 9, 14].map((number) => write(number, 'lowerRoman'))).toEqual(['i', 'iv', 'ix', 'xiv']);
    expect([1, 26, 27].map((number) => write(number, 'upperLetter'))).toEqual(['A', 'Z', 'AA']);
    expect([3, 10, 12, 20, 45].map((number) => write(number, 'chineseCounting'))).toEqual(['三', '十', '十二', '二十', '四十五']);
  });
});

it('joins the pieces Office cuts lines into', () => {
  const pieces = [
    { html: 'a', tags: [] },
    { html: 'b', tags: ['b'] },
    { html: 'c', tags: ['b'] },
    { html: '', tags: ['i'] },
    { html: 'd', tags: ['b', 'i'] },
  ];
  expect(join(pieces)).toBe('a<b>bc</b><b><i>d</i></b>');
});

describe('slides', () => {
  const slide = (number: number, text: string, id = String(number)): Section => {
    const block: Block = { key: text, html: `<p>${text}</p>` };
    return { id, kind: 'slide', number, blocks: text ? [block] : [], look: '' };
  };
  const show = (before: Section[], after: Section[]) =>
    pairSlides(before, after).map((pair) => `${pair.type} ${pair.before?.number ?? '-'} ${pair.after?.number ?? '-'}`);

  it('trusts the ids only while they are kept', () => {
    const before = [slide(1, 'intro', 'a'), slide(2, 'one two three', 'b')];
    expect(show(before, [slide(1, 'intro', 'a'), slide(2, 'all other words', 'b')])).toEqual(['same 1 1', 'changed 2 2']);
    // Here every slide has got a new id, so the same id means nothing.
    expect(show(before, [slide(1, 'intro', 'x'), slide(2, 'all other words', 'b')])).toEqual(['same 1 1', 'removed 2 -', 'added - 2']);
  });

  it('recognises a slide that moved', () => {
    const [a, b, c] = ['first', 'second', 'third'].map((text, at) => slide(at + 1, text));
    expect(show([a!, b!, c!], [{ ...b!, number: 1 }, { ...c!, number: 2 }, { ...a!, number: 3 }])).toEqual(['same 2 1', 'same 3 2', 'moved 1 3']);
  });
});

describe('workbooks', () => {
  const sheet = (name: string, lines: (string | [formula: string, result: string])[][], id = name): Sheet => ({
    id,
    name,
    hidden: false,
    columns: Math.max(0, ...lines.map((line) => line.length)),
    rows: new Map(
      lines.map((line, row) => [
        row,
        new Map(line.map((cell, column): [number, Value] => [column, typeof cell === 'string' ? { text: cell } : { formula: cell[0], text: cell[1] }])),
      ]),
    ),
  });
  const book = (...sheets: Sheet[]) => ({ sheets, others: '' });
  const show = (before: Sheet, after: Sheet) =>
    compareWorkbooks(book(before), book(after))[0]!.changes.map((change) => `${change.type} ${change.name}`);

  it('does not take a shifted formula for a changed one', () => {
    const before = sheet('S', [['a', '1'], ['b', '2'], ['sum', ['=SUM(B1:B2)', '3']]]);
    const after = sheet('S', [['new', '5'], ['a', '1'], ['b', '2'], ['sum', ['=SUM(B2:B3)', '3']]]);
    expect(show(before, after)).toEqual(['added 1']);
    const wrong = sheet('S', [['new', '5'], ['a', '1'], ['b', '2'], ['sum', ['=SUM(B3:B3)', '2']]]);
    expect(show(before, wrong)).toEqual(['added 1', 'formula B4']);
  });

  it('follows columns that were put in, also from other sheets', () => {
    const before = book(sheet('S', [['Name', 'Price'], ['x', '1']]), sheet('T', [[['=S!B2', '1']]]));
    const after = book(sheet('S', [['Name', 'Place', 'Price'], ['x', 'here', '1']]), sheet('T', [[['=S!C2', '1']]]));
    const [first, second] = compareWorkbooks(before, after);
    expect(first!.changes).toMatchObject([{ type: 'added', of: 'column', name: 'B' }]);
    expect(second!.type).toBe('same');
  });

  it('recognises a renamed sheet', () => {
    const [pair] = compareWorkbooks(book(sheet('Old', [['1']], '7')), book(sheet('New', [['1']], '7')));
    expect([pair!.type, pair!.before?.name, pair!.after?.name]).toEqual(['changed', 'Old', 'New']);
  });
});
