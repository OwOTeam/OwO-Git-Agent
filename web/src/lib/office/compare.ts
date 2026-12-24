import { align, type Row } from '../align';
import { adapted, cellName, columnName, type At } from './formula';
import type { Sheet, Value, Workbook } from './workbook';

export interface CellChange {
  /** `result`: the formula is the same, but it gives something else now. */
  type: 'value' | 'formula' | 'result';
  /** Such as `B7`: where it is now, or was if it is gone. */
  name: string;
  before?: Value;
  after?: Value;
}

/** A whole row or column that came or went. */
export interface LineChange {
  type: 'added' | 'removed';
  of: 'row' | 'column';
  /** Such as `5` or `D`. */
  name: string;
  /** What is in it, shortened. */
  text: string;
}

export interface GridCell {
  value?: Value;
  change?: CellChange;
}

export interface GridRow {
  type: Row<unknown>['type'];
  /** Numbers as Excel shows them, counted from one. */
  before?: number;
  after?: number;
  cells: GridCell[];
}

export interface GridColumn {
  type: 'same' | 'added' | 'removed';
  before?: number;
  after?: number;
}

export interface SheetPair {
  type: 'same' | 'changed' | 'added' | 'removed';
  before?: Sheet;
  after?: Sheet;
  columns: GridColumn[];
  rows: GridRow[];
  changes: (CellChange | LineChange)[];
}

/** Where rows and columns of the old sheet are in the new one. */
interface Moves {
  rows: Map<number, number>;
  columns: Map<number, number>;
}

interface Aligned {
  before?: Sheet;
  after?: Sheet;
  columns: GridColumn[];
  rows: Row<number>[];
}

export function compareWorkbooks(before: Workbook, after: Workbook): SheetPair[] {
  const pairs = pairSheets(before.sheets, after.sheets).map(alignSheets);
  // First all sheets, because formulas mention cells of other ones.
  const moves = new Map<string, Moves>();
  for (const { before: sheet, columns, rows } of pairs) {
    if (!sheet) continue;
    const known = <T extends { before?: number; after?: number }>(list: T[]) =>
      new Map(list.flatMap((item) => (item.before !== undefined && item.after !== undefined ? [[item.before, item.after]] : [])));
    moves.set(sheet.name, { rows: known(rows), columns: known(columns) });
  }
  return pairs.map((pair) => compareCells(pair, moves));
}

/** By name, because other programs number sheets anew. Then by number: renamed. */
function pairSheets(before: Sheet[], after: Sheet[]): { before?: Sheet; after?: Sheet }[] {
  const left = new Set(before);
  const partners = new Map<Sheet, Sheet>();
  for (const same of [(a: Sheet, b: Sheet) => a.name === b.name, (a: Sheet, b: Sheet) => a.id === b.id]) {
    for (const sheet of after) {
      const found = partners.has(sheet) ? undefined : [...left].find((other) => same(other, sheet));
      if (!found) continue;
      partners.set(sheet, found);
      left.delete(found);
    }
  }
  return [...after.map((sheet) => ({ before: partners.get(sheet), after: sheet })), ...[...left].map((sheet) => ({ before: sheet }))];
}

const cellsOf = (sheet: Sheet, row: number, columns: number[]) => {
  const cells = sheet.rows.get(row);
  return columns.map((column) => cells?.get(column)?.text ?? '');
};
const upTo = (count: number) => Array.from({ length: count }, (_, at) => at);

function alignSheets({ before, after }: { before?: Sheet; after?: Sheet }): Aligned {
  if (!before || !after) {
    const [sheet, side] = before ? [before, 'before' as const] : [after!, 'after' as const];
    const type = before ? ('removed' as const) : ('added' as const);
    return {
      before,
      after,
      columns: upTo(sheet.columns).map((column) => ({ type, [side]: column })),
      rows: [...sheet.rows.keys()].map((row) => ({ type, [side]: row })),
    };
  }
  const columns = alignColumns(before, after);
  const kept = columns.filter((column) => column.type === 'same');
  const [left, right] = [kept.map((column) => column.before!), kept.map((column) => column.after!)];
  const texts = {
    before: new Map([...before.rows.keys()].map((row) => [row, cellsOf(before, row, left)])),
    after: new Map([...after.rows.keys()].map((row) => [row, cellsOf(after, row, right)])),
  };
  // One list for both sides: the sides are told apart by the sign.
  const [olds, news] = [[...before.rows.keys()], [...after.rows.keys()].map((row) => -1 - row)];
  const cells = (item: number) => (item >= 0 ? texts.before.get(item)! : texts.after.get(-1 - item)!);
  const rows = align(olds, news, (item) => cells(item).join('\u0001'), (one, two) => alikeRows(cells(one), cells(two)));
  return {
    before,
    after,
    columns,
    rows: rows.map((row) => ({ ...row, after: row.after === undefined ? undefined : -1 - row.after })),
  };
}

function alikeRows(before: string[], after: string[]): number {
  let [same, filled] = [0, 0];
  before.forEach((text, at) => {
    if (text === '' && after[at] === '') return;
    filled++;
    if (text === after[at]) same++;
  });
  // The first cell is usually the name or number of the row.
  const first = before.findIndex((text, at) => text !== '' || after[at] !== '');
  const named = first >= 0 && before[first] === after[first];
  return filled ? Math.max(same / filled, named ? 0.45 : 0) : 0;
}

function alignColumns(before: Sheet, after: Sheet): GridColumn[] {
  const read = (sheet: Sheet, column: number) => [...sheet.rows.values()].map((cells) => cells.get(column)?.text ?? '');
  const items = [
    ...upTo(before.columns).map((at) => ({ at, texts: read(before, at) })),
    ...upTo(after.columns).map((at) => ({ at, texts: read(after, at) })),
  ].map((item) => ({ ...item, title: item.texts.find(Boolean), some: new Set(item.texts.filter(Boolean).slice(0, 300)) }));
  const rows = align(
    items.slice(0, before.columns),
    items.slice(before.columns),
    (item) => item.texts.join('\u0001'),
    (one, two) => {
      const same = [...one.some].filter((text) => two.some.has(text)).length;
      const share = same / Math.max(one.some.size, two.some.size, 1);
      return Math.max(share, one.title !== undefined && one.title === two.title ? 0.5 : 0);
    },
  );
  return rows.map((row) => ({
    type: row.type === 'changed' ? 'same' : row.type,
    before: row.before?.at,
    after: row.after?.at,
  }));
}

function compareCells({ before, after, columns, rows }: Aligned, moves: Map<string, Moves>): SheetPair {
  const both = before !== undefined && after !== undefined;
  const changes: SheetPair['changes'] = both ? columns.flatMap((column) => columnChange(before, after, column)) : [];
  const grid = rows.map((row): GridRow => {
    const cells = columns.map((column): GridCell => {
      const at = (sheet: Sheet | undefined, line?: number, place?: number) =>
        line === undefined || place === undefined ? undefined : sheet?.rows.get(line)?.get(place);
      const old = at(before, row.before, column.before);
      const now = at(after, row.after, column.after);
      const paired = both && row.before !== undefined && row.after !== undefined && column.type === 'same';
      const type = paired ? difference(old, now, before.name, moves) : null;
      if (!type) return { value: now ?? old };
      return { value: now ?? old, change: { type, name: cellName({ row: row.after!, column: column.after! }), before: old, after: now } };
    });
    const [one, two] = [row.before, row.after].map((line) => (line === undefined ? undefined : line + 1));
    const line = { before: one, after: two, cells };
    if (row.type === 'added' || row.type === 'removed') {
      if (both) changes.push({ type: row.type, of: 'row', name: String(two ?? one), text: short(cells.map((cell) => cell.value?.text)) });
      return { type: row.type, ...line };
    }
    const found = cells.flatMap((cell) => cell.change ?? []);
    changes.push(...found);
    // Rows that only have the same place in the list may be equal after all.
    return { type: found.length ? 'changed' : 'same', ...line };
  });
  const renamed = both && (before.name !== after.name || before.hidden !== after.hidden);
  const type = !before ? 'added' : !after ? 'removed' : changes.length || renamed ? 'changed' : 'same';
  return { type, before, after, columns, rows: grid, changes };
}

const short = (texts: (string | undefined)[]) => {
  const text = texts.filter(Boolean).join(' · ');
  return text.length > 80 ? `${text.slice(0, 80)}…` : text;
};

function columnChange(before: Sheet, after: Sheet, column: GridColumn): LineChange[] {
  if (column.type === 'same') return [];
  const [sheet, at] = column.type === 'added' ? [after, column.after!] : [before, column.before!];
  const texts = [...sheet.rows.values()].map((cells) => cells.get(at)?.text);
  // An empty column between two others is nothing to talk about.
  return texts.some(Boolean) ? [{ type: column.type, of: 'column', name: columnName(at), text: short(texts) }] : [];
}

function difference(old: Value | undefined, now: Value | undefined, sheet: string, moves: Map<string, Moves>): CellChange['type'] | null {
  if (!old && !now) return null;
  if (old?.formula !== now?.formula) {
    const moved = old?.formula && adapted(old.formula, (at, other) => whereTo(at, moves.get(other ?? sheet)));
    if (!moved || moved !== now?.formula) return old?.formula || now?.formula ? 'formula' : 'value';
  }
  if (old?.text === now?.text) return null;
  return now?.formula ? 'result' : 'value';
}

/** Empty rows are in no list. They moved as far as the last row before them. */
function whereTo(at: At, moves: Moves | undefined): At | null {
  if (!moves) return null;
  const find = (known: Map<number, number>, wanted: number): number => {
    for (let near = wanted; near >= 0 && near > wanted - 2000; near--) {
      const found = known.get(near);
      if (found !== undefined) return found + wanted - near;
    }
    return wanted;
  };
  return { row: find(moves.rows, at.row), column: find(moves.columns, at.column) };
}
