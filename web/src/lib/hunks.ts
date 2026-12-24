import type { FileDiff, Hunk } from '../api/types';

export interface Part {
  /** Number of the first line in the file, counted from one. */
  first: number;
  lines: string[];
}

/** What a part of a difference looks like in the file as it is now. */
export function currentLines(hunk: Hunk): Part {
  const lines = hunk.lines.filter((line) => line.kind === 'context' || line.kind === 'added');
  return { first: lines[0]?.new_no ?? 1, lines: lines.map((line) => line.text) };
}

/** An empty field means no line at all, not one empty line. */
export const toLines = (text: string) => (text === '' ? [] : text.split('\n'));

/** Where a line of the difference begins in the text to be edited. */
export function offsetOf(hunk: Hunk, index: number): number {
  let offset = 0;
  for (const line of hunk.lines.slice(0, index)) {
    if (line.kind === 'context' || line.kind === 'added') offset += line.text.length + 1;
  }
  return offset;
}

/** Numbers the lines the way the file does, if only a part of it was compared. Such a part may end without a line break. */
export function shiftLines(diff: FileDiff, by: number): FileDiff {
  const move = (number: number | null) => number && number + by;
  const shift = (hunk: Hunk): Hunk => ({
    ...hunk,
    lines: hunk.lines.filter((line) => line.kind !== 'no_newline').map((line) => ({ ...line, old_no: move(line.old_no), new_no: move(line.new_no) })),
  });
  return { ...diff, hunks: diff.hunks.map(shift) };
}
