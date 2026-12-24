import { Package, attribute, kid, kids } from './package';
import { readCellName, shifted, type At } from './formula';

export interface Value {
  /** As it is shown, without colours and thousands separators. */
  text: string;
  formula?: string;
}

export interface Sheet {
  id: string;
  name: string;
  hidden: boolean;
  /** Rows by number; cells by column. Both may have gaps. */
  rows: Map<number, Map<number, Value>>;
  columns: number;
}

export interface Workbook {
  sheets: Sheet[];
  /** Fingerprint of charts and the like, which are not compared. */
  others: string;
}

export async function readWorkbook(blob: Blob): Promise<Workbook> {
  const source = await Package.open(blob);
  const main = await source.main();
  const [root, relations] = [await source.xml(main), await source.relations(main)];
  const part = (type: string) => [...relations.values()].find((relation) => relation.type === type)?.target;
  const shared = part('sharedStrings');
  const strings = kids(shared ? await source.xml(shared) : null, 'si').map(plain);
  const styles = part('styles');
  const formats = readFormats(styles ? await source.xml(styles) : null);
  const early = ['1', 'true'].includes(attribute(kid(root, 'workbookPr'), 'date1904') ?? '');

  const sheets: Sheet[] = [];
  for (const item of kids(kid(root, 'sheets'), 'sheet')) {
    const link = [...item.attributes].find((entry) => entry.prefix && entry.localName === 'id')?.value;
    const target = link ? relations.get(link) : undefined;
    // A sheet may also be a single chart.
    const sheet = target?.type === 'worksheet' ? await source.xml(target.target) : null;
    if (!sheet) continue;
    const rows = readRows(sheet, strings, formats, early);
    sheets.push({
      id: item.getAttribute('sheetId') ?? '',
      name: item.getAttribute('name') ?? '',
      hidden: (item.getAttribute('state') ?? 'visible') !== 'visible',
      rows,
      columns: [...rows.values()].reduce((most, cells) => Math.max(most, ...[...cells.keys()].map((at) => at + 1)), 0),
    });
  }
  return { sheets, others: source.sums(/\/(charts\/chart|diagrams\/data|media\/|embeddings\/|pivotTables\/)/) };
}

/** Text with several looks is stored in pieces. Reading aids are left out. */
function plain(item: Element): string {
  const pieces = [...kids(item, 't'), ...kids(item, 'r').flatMap((run) => kids(run, 't'))];
  return pieces.map((piece) => piece.textContent).join('');
}

function readRows(sheet: Element, strings: string[], formats: Format[], early: boolean) {
  const rows = new Map<number, Map<number, Value>>();
  const sharedFormulas = new Map<string, { formula: string; at: At }>();
  let row = -1;
  for (const line of kids(kid(sheet, 'sheetData'), 'row')) {
    row = Number(line.getAttribute('r') ?? row + 2) - 1;
    const cells = new Map<number, Value>();
    let column = -1;
    for (const cell of kids(line, 'c')) {
      const name = cell.getAttribute('r');
      column = name ? readCellName(name).column : column + 1;
      const formula = formulaOf(cell, { row, column }, sharedFormulas);
      const text = textOf(cell, strings, formats[Number(cell.getAttribute('s') ?? 0)] ?? 'number', early);
      if (text !== '' || formula) cells.set(column, { text, formula });
    }
    if (cells.size) rows.set(row, cells);
  }
  return rows;
}

function formulaOf(cell: Element, at: At, known: Map<string, { formula: string; at: At }>): string | undefined {
  const element = kid(cell, 'f');
  if (!element) return undefined;
  const text = element.textContent ?? '';
  const group = element.getAttribute('t') === 'shared' ? element.getAttribute('si') : null;
  if (group === null) return text ? `=${text}` : undefined;
  if (text) {
    known.set(group, { formula: text, at });
    return `=${text}`;
  }
  const first = known.get(group);
  return first && `=${shifted(first.formula, at.row - first.at.row, at.column - first.at.column)}`;
}

type Format = 'number' | 'percent' | 'date' | 'time' | 'moment';

/** What a number means is only in its format. */
function readFormats(styles: Element | null): Format[] {
  const own = new Map(
    kids(kid(styles, 'numFmts'), 'numFmt').map((item) => [
      Number(item.getAttribute('numFmtId')),
      item.getAttribute('formatCode') ?? '',
    ]),
  );
  return kids(kid(styles, 'cellXfs'), 'xf').map((look) => {
    const id = Number(look.getAttribute('numFmtId') ?? 0);
    const code = own.get(id);
    if (code !== undefined) return meaningOf(code);
    if (id === 9 || id === 10) return 'percent';
    if (id === 22) return 'moment';
    if ((id >= 14 && id <= 17) || (id >= 27 && id <= 31) || (id >= 50 && id <= 58) || id === 36) return 'date';
    if ((id >= 18 && id <= 21) || (id >= 45 && id <= 47) || (id >= 32 && id <= 35)) return 'time';
    return 'number';
  });
}

export function meaningOf(code: string): Format {
  // Words in quotes, colours in brackets and signs after a backslash say nothing.
  const bare = code.split(';')[0]!.replace(/"[^"]*"|\\.|\[(?!h|m|s)[^\]]*\]|_./gi, '');
  if (bare.includes('%')) return 'percent';
  if (/general/i.test(bare)) return 'number';
  const [day, hour] = [/[yd]/i.test(bare) || /m{3,}/i.test(bare), /[hs]/i.test(bare)];
  if (day) return hour ? 'moment' : 'date';
  return hour ? 'time' : /m/i.test(bare) ? 'date' : 'number';
}

function textOf(cell: Element, strings: string[], format: Format, early: boolean): string {
  const value = kid(cell, 'v')?.textContent ?? '';
  switch (cell.getAttribute('t')) {
    case 's':
      return strings[Number(value)] ?? '';
    case 'inlineStr':
      return plain(kid(cell, 'is') ?? cell);
    case 'b':
      return value === '1' ? 'TRUE' : 'FALSE';
    case 'str':
    case 'e':
    case 'd':
      return value;
    default:
      return value === '' ? '' : showNumber(Number(value), format, early);
  }
}

export function showNumber(number: number, format: Format, early = false): string {
  // 0.1 + 0.2 is stored as 0.30000000000000004.
  const round = (value: number) => String(Number(value.toPrecision(15)));
  if (!Number.isFinite(number)) return '';
  if (format === 'percent') return `${round(number * 100)}%`;
  if (format === 'number' || number < 0) return round(number);
  // Days since the end of 1899. Excel thinks that 1900 was a leap year.
  const days = early ? number + 1462 : number < 60 ? number + 1 : number;
  const moment = new Date(Math.round((days - 25569) * 86_400) * 1000).toISOString();
  const [date, time] = [moment.slice(0, 10), moment.slice(11, 19).replace(/:00$/, '')];
  if (format === 'time' || (format === 'moment' && number < 1)) return time;
  return format === 'moment' || number % 1 ? `${date} ${time}` : date;
}
