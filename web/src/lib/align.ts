export interface Row<T> {
  type: 'same' | 'changed' | 'added' | 'removed';
  before?: T;
  after?: T;
}

/** More comparisons than this would be felt while typing. */
const MOST = 4_000_000;

/**
 * Puts two lists side by side so that equal items meet (longest common
 * subsequence). What was replaced stands in one row as `changed`.
 */
export function align<T>(before: T[], after: T[], key: (item: T) => string): Row<T>[] {
  const left = before.map(key);
  const right = after.map(key);
  let start = 0;
  while (start < left.length && start < right.length && left[start] === right[start]) start++;
  let end = 0;
  const most = Math.min(left.length, right.length) - start;
  while (end < most && left[left.length - 1 - end] === right[right.length - 1 - end]) end++;

  const rows: Row<T>[] = [];
  const same = (from: number, to: number, count: number) => {
    for (let at = 0; at < count; at++) rows.push({ type: 'same', before: before[from + at], after: after[to + at] });
  };
  same(0, 0, start);
  let [i, j] = [start, start];
  const [lastLeft, lastRight] = [left.length - end, right.length - end];
  for (const [x, y] of common(left.slice(start, lastLeft), right.slice(start, lastRight))) {
    replaced(rows, before.slice(i, start + x), after.slice(j, start + y));
    same(start + x, start + y, 1);
    [i, j] = [start + x + 1, start + y + 1];
  }
  replaced(rows, before.slice(i, lastLeft), after.slice(j, lastRight));
  same(lastLeft, lastRight, end);
  return rows;
}

function replaced<T>(rows: Row<T>[], old: T[], fresh: T[]) {
  for (let at = 0; at < Math.max(old.length, fresh.length); at++) {
    if (at >= old.length) rows.push({ type: 'added', after: fresh[at] });
    else if (at >= fresh.length) rows.push({ type: 'removed', before: old[at] });
    else rows.push({ type: 'changed', before: old[at], after: fresh[at] });
  }
}

/** Positions of the items both lists have, in order. */
function common(left: string[], right: string[]): [number, number][] {
  if (!left.length || !right.length || left.length * right.length > MOST) return [];
  const width = right.length + 1;
  const lengths = new Uint32Array((left.length + 1) * width);
  for (let i = left.length - 1; i >= 0; i--) {
    for (let j = right.length - 1; j >= 0; j--) {
      lengths[i * width + j] =
        left[i] === right[j]
          ? lengths[(i + 1) * width + j + 1]! + 1
          : Math.max(lengths[(i + 1) * width + j]!, lengths[i * width + j + 1]!);
    }
  }
  const pairs: [number, number][] = [];
  for (let i = 0, j = 0; i < left.length && j < right.length; ) {
    if (left[i] === right[j]) pairs.push([i++, j++]);
    else if (lengths[(i + 1) * width + j]! >= lengths[i * width + j + 1]!) i++;
    else j++;
  }
  return pairs;
}
