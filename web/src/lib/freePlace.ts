export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** Something that should stay visible. The higher the weight, the more so. */
export interface InTheWay extends Box {
  weight: number;
}

const ROWS = 24;
/** So much stays free around it, in pixels. */
const GAP = 4;

const meets = (a: Box, b: Box) =>
  a.left < b.left + b.width + GAP &&
  b.left < a.left + a.width + GAP &&
  a.top < b.top + b.height + GAP &&
  b.top < a.top + a.height + GAP;

export const covered = (box: Box, things: InTheWay[]) =>
  things.reduce((sum, thing) => sum + (meets(box, thing) ? thing.weight : 0), 0);

/** The place that covers the least. Of several, the one nearest to where it is. */
export function freePlace(box: Box, room: Box, things: InTheWay[]): Box {
  const free = { x: Math.max(0, room.width - box.width), y: Math.max(0, room.height - box.height) };
  const columns = [box.left, ...[1, 0.5, 0].map((part) => room.left + free.x * part)];
  const rows = [box.top, ...Array.from({ length: ROWS + 1 }, (_, row) => room.top + (free.y * row) / ROWS)];
  let best = box;
  let least = Infinity;
  for (const left of columns) {
    for (const top of rows) {
      const place = { ...box, left, top };
      const way = Math.abs(left - box.left) / room.width + Math.abs(top - box.top) / room.height;
      // Less than 1, so it never outweighs something that would be covered.
      const cost = covered(place, things) + way / 2;
      if (cost < least) [best, least] = [place, cost];
    }
  }
  return best;
}
