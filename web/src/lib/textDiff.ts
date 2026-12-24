import type { DiffLine, FileDiff, Hunk } from '../api/types';
import { align } from './align';

/** Lines shown around a change, as Git does. */
const AROUND = 3;
/** As many as the service sends for a difference of Git. */
const MOST = 6000;

const linesOf = (text: string) => {
  const lines = text.split('\n');
  if (lines.at(-1) === '') lines.pop();
  return lines;
};

/** One text as it is, without marks. */
export function plainText(path: string, text: string, kind: 'context' | 'added' | 'removed' = 'context'): FileDiff {
  const all = linesOf(text);
  const lines = all.slice(0, MOST).map((line, at): DiffLine => {
    const number = at + 1;
    return { kind, text: line, old_no: kind === 'removed' ? number : null, new_no: kind === 'removed' ? null : number };
  });
  const hunks = lines.length ? [{ header: '', fingerprint: 'all', lines }] : [];
  return { path, binary: false, truncated: all.length > MOST, hunks, version: 'plain' };
}

/** What differs between two texts that Git has not compared. */
export function textDiff(path: string, before: string, after: string): FileDiff {
  const [left, right] = [linesOf(before), linesOf(after)];
  const lines: DiffLine[] = [];
  let [old, fresh] = [0, 0];
  let [removed, added]: [DiffLine[], DiffLine[]] = [[], []];
  // All lines that went stand above those that came, as in any difference.
  const flush = () => {
    lines.push(...removed, ...added);
    [removed, added] = [[], []];
  };
  for (const row of align(left, right, (line) => line)) {
    if (row.type === 'same') {
      flush();
      lines.push({ kind: 'context', text: row.after!, old_no: ++old, new_no: ++fresh });
      continue;
    }
    if (row.before !== undefined) removed.push({ kind: 'removed', text: row.before, old_no: ++old, new_no: null });
    if (row.after !== undefined) added.push({ kind: 'added', text: row.after, old_no: null, new_no: ++fresh });
  }
  flush();
  const hunks = cut(lines);
  let left_ = MOST;
  const shown = hunks.flatMap((hunk) => {
    const part = hunk.lines.slice(0, left_);
    left_ -= part.length;
    return part.length ? [{ ...hunk, lines: part }] : [];
  });
  return { path, binary: false, truncated: left_ === 0, hunks: shown, version: 'compared' };
}

/** Only what is near a change. */
function cut(lines: DiffLine[]): Hunk[] {
  const hunks: Hunk[] = [];
  let [start, end] = [-1, -1];
  const close = () => {
    if (start < 0) return;
    const part = lines.slice(start, end);
    const range = (side: 'old_no' | 'new_no') => {
      const numbers = part.flatMap((line) => line[side] ?? []);
      return `${numbers[0] ?? 0},${numbers.length}`;
    };
    const header = `@@ -${range('old_no')} +${range('new_no')} @@`;
    hunks.push({ header, fingerprint: `${start}`, lines: part });
  };
  lines.forEach((line, at) => {
    if (line.kind === 'context') return;
    const from = Math.max(0, at - AROUND);
    if (start < 0 || from > end) {
      close();
      start = from;
    }
    end = Math.min(lines.length, at + AROUND + 1);
  });
  close();
  return hunks;
}
