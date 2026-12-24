import { align } from './align';

const segmenter = new Intl.Segmenter(undefined, { granularity: 'word' });
const wordsOf = (text: string) => Array.from(segmenter.segment(text), (part) => part.segment);

/** How much of the longer text is also in the other one, whatever the order. */
export function likeness(before: string, after: string): number {
  if (before === after) return 1;
  const left = new Map<string, number>();
  let [size, other, same] = [0, 0, 0];
  for (const word of wordsOf(before)) {
    if (!word.trim()) continue;
    left.set(word, (left.get(word) ?? 0) + 1);
    size += word.length;
  }
  for (const word of wordsOf(after)) {
    if (!word.trim()) continue;
    other += word.length;
    const count = left.get(word);
    if (!count) continue;
    left.set(word, count - 1);
    same += word.length;
  }
  return size || other ? same / Math.max(size, other) : 0;
}

type Range = [from: number, to: number];

/** Which letters of two texts differ, word by word. Null if hardly any agree. */
export function changedRanges(before: string, after: string): { before: Range[]; after: Range[] } | null {
  const rows = align(wordsOf(before), wordsOf(after), (word) => word);
  const found = { before: [] as Range[], after: [] as Range[] };
  const at = { before: 0, after: 0 };
  let same = 0;
  const step = (side: 'before' | 'after', word: string | undefined, changed: boolean) => {
    if (word === undefined) return;
    const from = at[side];
    at[side] += word.length;
    const last = found[side].at(-1);
    if (!changed) return;
    if (last && last[1] === from) last[1] = at[side];
    else found[side].push([from, at[side]]);
  };
  for (const row of rows) {
    if (row.type === 'same') same += row.before!.length;
    step('before', row.before, row.type !== 'same');
    step('after', row.after, row.type !== 'same');
  }
  // A new sentence is easier to read as a whole.
  return same * 3 < Math.max(before.length, after.length) ? null : found;
}

/** Puts `<mark>` around ranges of the text of an element. */
export function markRanges(root: Node, ranges: Range[]) {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const nodes: Text[] = [];
  while (walker.nextNode()) nodes.push(walker.currentNode as Text);
  let offset = 0;
  for (const node of nodes) {
    const start = offset;
    offset += node.data.length;
    // From the end, so that earlier positions in the node stay right.
    for (const [from, to] of ranges.filter(([from, to]) => from < offset && to > start).reverse()) {
      const part = node.splitText(Math.max(from - start, 0));
      part.splitText(Math.min(to - Math.max(from, start), part.data.length));
      if (!part.data.trim()) continue;
      const mark = document.createElement('mark');
      part.replaceWith(mark);
      mark.append(part);
    }
  }
}
