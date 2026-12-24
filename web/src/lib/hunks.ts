import type { Hunk } from '../api/types';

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
