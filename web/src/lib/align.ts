export interface Row<T> {
  type: 'same' | 'changed' | 'added' | 'removed';
  before?: T;
  after?: T;
}

/** More comparisons than this would be felt while typing. */
const MOST = 4_000_000;
/** Judging how alike two items are takes longer than comparing them. */
const MOST_JUDGED = 40_000;
/** Below this, two items have little to do with each other. */
export const ALIKE = 0.4;

/** From 0 (nothing in common) to 1. */
export type Likeness<T> = (before: T, after: T) => number;

/**
 * Puts two lists side by side so that equal items meet (longest common
 * subsequence). What was replaced stands in one row as `changed`. With
 * `likeness`, a changed item finds its successor also when new ones came
 * in between.
 */
export function align<T>(
  before: T[],
  after: T[],
  key: (item: T) => string,
  likeness?: Likeness<T>,
): Row<T>[] {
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
    replaced(rows, before.slice(i, start + x), after.slice(j, start + y), likeness);
    same(start + x, start + y, 1);
    [i, j] = [start + x + 1, start + y + 1];
  }
  replaced(rows, before.slice(i, lastLeft), after.slice(j, lastRight), likeness);
  same(lastLeft, lastRight, end);
  return rows;
}

function replaced<T>(rows: Row<T>[], old: T[], fresh: T[], likeness?: Likeness<T>) {
  const inOrder = (left: T[], right: T[]) => {
    for (let at = 0; at < Math.max(left.length, right.length); at++) {
      if (at >= left.length) rows.push({ type: 'added', after: right[at] });
      else if (at >= right.length) rows.push({ type: 'removed', before: left[at] });
      else rows.push({ type: 'changed', before: left[at], after: right[at] });
    }
  };
  let [i, j] = [0, 0];
  for (const [x, y] of likeness ? partners(old, fresh, likeness) : []) {
    inOrder(old.slice(i, x), fresh.slice(j, y));
    rows.push({ type: 'changed', before: old[x], after: fresh[y] });
    [i, j] = [x + 1, y + 1];
  }
  inOrder(old.slice(i), fresh.slice(j));
}

/** The pairs, in order, that are most alike all together. */
function partners<T>(old: T[], fresh: T[], likeness: Likeness<T>): [number, number][] {
  if (!old.length || !fresh.length || old.length * fresh.length > MOST_JUDGED) return [];
  const width = fresh.length + 1;
  const alike = new Float64Array(old.length * fresh.length);
  const best = new Float64Array((old.length + 1) * width);
  for (let i = old.length - 1; i >= 0; i--) {
    for (let j = fresh.length - 1; j >= 0; j--) {
      const score = likeness(old[i]!, fresh[j]!);
      alike[i * fresh.length + j] = score >= ALIKE ? score : 0;
      best[i * width + j] = Math.max(
        best[(i + 1) * width + j]!,
        best[i * width + j + 1]!,
        score >= ALIKE ? best[(i + 1) * width + j + 1]! + score : 0,
      );
    }
  }
  const pairs: [number, number][] = [];
  for (let i = 0, j = 0; i < old.length && j < fresh.length; ) {
    const score = alike[i * fresh.length + j]!;
    const here = best[i * width + j]!;
    if (score && here === best[(i + 1) * width + j + 1]! + score) pairs.push([i++, j++]);
    else if (here === best[(i + 1) * width + j]!) i++;
    else j++;
  }
  return pairs;
}

/** Positions of the items both lists have, in order. */
function common(left: string[], right: string[]): [number, number][] {
  if (!left.length || !right.length) return [];
  if (left.length * right.length > MOST) return commonInLong(left, right);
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

/**
 * For long lists: what occurs exactly once on both sides divides them into
 * pieces that are short enough.
 */
function commonInLong(left: string[], right: string[]): [number, number][] {
  const once = (list: string[]) => {
    const places = new Map<string, number>();
    list.forEach((item, at) => places.set(item, places.has(item) ? -1 : at));
    return places;
  };
  const places = once(right);
  const shared: [number, number][] = [];
  for (const [item, at] of once(left)) {
    const other = places.get(item) ?? -1;
    if (at >= 0 && other >= 0) shared.push([at, other]);
  }
  const fixed = rising(shared);
  if (!fixed.length) return [];
  const pairs: [number, number][] = [];
  let [i, j] = [0, 0];
  for (const [x, y] of [...fixed, [left.length, right.length] as [number, number]]) {
    // Without anything unique in between, a piece may still be too long.
    const [one, two] = [left.slice(i, x), right.slice(j, y)];
    if (one.length * two.length <= MOST) for (const [a, b] of common(one, two)) pairs.push([i + a, j + b]);
    if (x < left.length) pairs.push([x, y]);
    [i, j] = [x + 1, y + 1];
  }
  return pairs;
}

/** The longest series in which the second number rises too. */
function rising(pairs: [number, number][]): [number, number][] {
  const ends: number[] = [];
  const previous: number[] = [];
  pairs.forEach(([, value], at) => {
    let [low, high] = [0, ends.length];
    while (low < high) {
      const middle = (low + high) >> 1;
      if (pairs[ends[middle]!]![1] < value) low = middle + 1;
      else high = middle;
    }
    previous[at] = low ? ends[low - 1]! : -1;
    ends[low] = at;
  });
  const found: [number, number][] = [];
  for (let at = ends.at(-1) ?? -1; at >= 0; at = previous[at]!) found.push(pairs[at]!);
  return found.reverse();
}
