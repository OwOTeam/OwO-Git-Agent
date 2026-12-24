/** A place in a sheet, both counted from zero. */
export interface At {
  row: number;
  column: number;
}

export function columnName(column: number): string {
  let name = '';
  for (let rest = column + 1; rest > 0; rest = Math.floor((rest - 1) / 26)) {
    name = String.fromCharCode(65 + ((rest - 1) % 26)) + name;
  }
  return name;
}

export function columnNumber(name: string): number {
  return [...name.toUpperCase()].reduce((number, letter) => number * 26 + letter.charCodeAt(0) - 64, 0) - 1;
}

export const cellName = ({ row, column }: At) => `${columnName(column)}${row + 1}`;

export function readCellName(name: string): At {
  const [, letters = 'A', digits = '1'] = name.match(/^([A-Z]+)(\d+)$/i) ?? [];
  return { column: columnNumber(letters), row: Number(digits) - 1 };
}

/** The last column is XFD. What comes after it can only be a name. */
const COLUMNS = 16_384;

/* A text in quotes, a sheet in front of a cell, the cell itself. LOG10 is
   followed by a bracket, so it is a function. */
const REFERENCE = /"(?:[^"]|"")*"|((?:'(?:[^']|'')+'|[\p{L}_][\p{L}\p{N}_.]*)!)?(?<![\p{L}\p{N}_.])(\$?)([A-Z]{1,3})(\$?)(\d{1,7})(?![\p{L}\p{N}_.(])/gu;

/** Rewrites every cell a formula mentions. `move` gets the sheet in front, if there is one. */
function rewrite(
  formula: string,
  move: (at: At, fixed: { row: boolean; column: boolean }, sheet: string | undefined) => At | null,
): string {
  return formula.replace(
    REFERENCE,
    (whole, sheet: string | undefined, fixedColumn = '', letters?: string, fixedRow = '', digits?: string) => {
      if (!letters || !digits) return whole;
      const name = sheet?.slice(0, -1).replace(/^'|'$/g, '').replaceAll("''", "'");
      const at = { column: columnNumber(letters), row: Number(digits) - 1 };
      if (at.column >= COLUMNS) return whole;
      const next = move(at, { row: fixedRow === '$', column: fixedColumn === '$' }, name);
      if (!next) return whole;
      return `${sheet ?? ''}${fixedColumn}${columnName(next.column)}${fixedRow}${next.row + 1}`;
    },
  );
}

/** The formula of a cell that shares it with another: only the distance counts. */
export const shifted = (formula: string, rows: number, columns: number) =>
  rewrite(formula, (at, fixed) => ({
    row: fixed.row ? at.row : at.row + rows,
    column: fixed.column ? at.column : at.column + columns,
  }));

/** The formula as Excel adapts it when rows and columns are put in or taken out. */
export const adapted = (formula: string, whereTo: (at: At, sheet: string | undefined) => At | null) =>
  rewrite(formula, (at, _fixed, sheet) => whereTo(at, sheet));
