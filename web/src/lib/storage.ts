import type { StorageEntry, StorageKind, StorageLevel } from '../api/types';

export const KINDS: StorageKind[] = ['tracked', 'history', 'ignored', 'new'];

/** Smaller parts could neither be read nor pointed at. */
const SMALLEST = 1 / 250;

export interface Cell {
  /** `null` stands for everything that is too small. */
  entry: StorageEntry | null;
  size: number;
}

/** What gets a place of its own in the chart, the largest first. */
export function cellsOf({ entries, size, rest }: StorageLevel): Cell[] {
  const shown = entries.filter((entry) => entry.size > size * SMALLEST);
  const others = rest + entries.reduce((sum, entry) => sum + entry.size, 0) - shown.reduce((sum, entry) => sum + entry.size, 0);
  const cells: Cell[] = shown.map((entry) => ({ entry, size: entry.size }));
  if (others > size * SMALLEST) cells.push({ entry: null, size: others });
  return cells;
}

/** What most of it is. */
export const mainKind = (space: Record<StorageKind, number>): StorageKind =>
  KINDS.reduce((most, kind) => (space[kind] > space[most] ? kind : most));

export const below = (path: string, name: string) => (path ? `${path}/${name}` : name);

/** Every folder on the way, such as `['web', 'web/src']`. */
export function wayTo(path: string): string[] {
  const names = path.split('/').filter(Boolean);
  return names.map((_, at) => names.slice(0, at + 1).join('/'));
}

/** In percent of the area. */
export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

/**
 * Divides an area into boxes as large as the values, all as square as
 * possible ("squarified treemap"). Expects the largest value first; only what
 * is left over at the end may be larger than the one before it.
 */
export function treemap(values: number[], width: number, height: number): Box[] {
  const total = values.reduce((sum, value) => sum + value, 0);
  if (!total || !width || !height) return [];
  const areas = values.map((value) => (value / total) * width * height);
  const boxes: Box[] = [];
  let [left, top, wide, high] = [0, 0, width, height];
  let at = 0;
  while (at < areas.length) {
    const side = Math.max(Math.min(wide, high), Number.EPSILON);
    let row = [areas[at]!];
    // One more is added to the row as long as that makes it squarer.
    while (at + row.length < areas.length) {
      const longer = [...row, areas[at + row.length]!];
      if (worst(longer, side) > worst(row, side)) break;
      row = longer;
    }
    const sum = row.reduce((all, area) => all + area, 0);
    const depth = sum / side;
    let along = 0;
    for (const area of row) {
      const length = area / Math.max(depth, Number.EPSILON);
      const box =
        wide >= high
          ? { left, top: top + along, width: depth, height: length }
          : { left: left + along, top, width: length, height: depth };
      boxes.push({
        left: (box.left / width) * 100,
        top: (box.top / height) * 100,
        width: (box.width / width) * 100,
        height: (box.height / height) * 100,
      });
      along += length;
    }
    if (wide >= high) [left, wide] = [left + depth, wide - depth];
    else [top, high] = [top + depth, high - depth];
    at += row.length;
  }
  return boxes;
}

/** How far the least square box of a row is from a square. */
function worst(row: number[], side: number): number {
  const sum = row.reduce((all, area) => all + area, 0);
  const [largest, smallest] = [Math.max(...row), Math.min(...row)];
  return Math.max((side ** 2 * largest) / sum ** 2, sum ** 2 / (side ** 2 * smallest));
}
