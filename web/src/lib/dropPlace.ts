/** Next to which card another one is let go. */
export type Beside = { before: string } | { after: string };

export interface Box {
  id: string;
  left: number;
  top: number;
  right: number;
  bottom: number;
}

const distance = (from: number, to: number, at: number) => Math.max(from - at, 0, at - to);

/**
 * The gap that is nearest to the pointer. In one column, the upper half of a
 * card means above it. Where cards stand side by side, the left half means before.
 */
export function gapAt(boxes: Box[], x: number, y: number): Beside | null {
  if (!boxes.length) return null;
  const far = (box: Box) => distance(box.left, box.right, x) ** 2 + distance(box.top, box.bottom, y) ** 2;
  const nearest = boxes.reduce((best, box) => (far(box) < far(best) ? box : best));
  const oneColumn = boxes.every((box) => Math.abs(box.left - boxes[0]!.left) < 2);
  const isFirstHalf = oneColumn ? y < (nearest.top + nearest.bottom) / 2 : x < (nearest.left + nearest.right) / 2;
  if (isFirstHalf) return { before: nearest.id };
  // Below a card is above the next one: the same gap must not look like two.
  const next = boxes[boxes.indexOf(nearest) + 1];
  return next ? { before: next.id } : { after: nearest.id };
}

/** Whether a card would stay where it is. `order` is the column with the card. */
export function isSamePlace(order: string[], id: string, beside: Beside): boolean {
  const at = order.indexOf(id);
  if (at < 0) return false;
  return 'before' in beside ? order[at + 1] === beside.before : order[at - 1] === beside.after && at === order.length - 1;
}

/** One place up or down in a column. `null` at its end. */
export function stepFrom(order: string[], id: string, by: 1 | -1): Beside | null {
  const at = order.indexOf(id);
  const other = at < 0 ? undefined : order[at + by];
  if (other === undefined) return null;
  return by < 0 ? { before: other } : { after: other };
}
