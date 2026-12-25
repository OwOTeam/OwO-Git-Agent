/** Where a box lies on the sheet. */
export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface Route {
  /** The path of an SVG. */
  line: string;
  /** Where its button lies. */
  at: { x: number; y: number };
}

type Point = [x: number, y: number];

/** A button is 24 wide, and two beside each other must not touch. */
const NEAREST = 24;
const APART = 35;
/** As many fit between two columns. */
const LANES = 3;

/** A point of a curve with four points, `part` of the way along. */
function along([a, b, c, d]: [Point, Point, Point, Point], part: number) {
  const rest = 1 - part;
  const mix = (axis: 0 | 1) => rest ** 3 * a[axis] + 3 * rest ** 2 * part * b[axis] + 3 * rest * part ** 2 * c[axis] + part ** 3 * d[axis];
  return { x: mix(0), y: mix(1) };
}

function curve(points: [Point, Point, Point, Point], part: number): Route {
  const [a, b, c, d] = points.map((point) => point.map((value) => Math.round(value * 10) / 10).join(' '));
  return { line: `M ${a} C ${b}, ${c}, ${d}`, at: along(points, part) };
}

/** Below the middle, where the lines of the tree arrive. */
const height = (box: Box) => box.y + box.height - Math.min(16, box.height / 4);

/**
 * Lines between boxes that stand in columns. Two in one column are connected
 * around their right side, each line in a lane of its own.
 */
export function routes(pairs: [Box, Box][], gap: number): Route[] {
  const beside = pairs.map(([a, b]) => Math.abs(a.x - b.x) < Math.min(a.width, b.width) / 2);
  const taken: { x: number; top: number; bottom: number; lane: number }[] = [];
  const lanes = new Map<number, number>();
  const length = (at: number) => Math.abs(pairs[at]![0].y - pairs[at]![1].y);
  // The short ones first, so that the long ones lead around them.
  const order = pairs.map((_, at) => at).filter((at) => beside[at]);
  for (const at of order.sort((one, other) => length(one) - length(other))) {
    const [a, b] = pairs[at]!;
    const [top, bottom] = [Math.min(height(a), height(b)), Math.max(height(a), height(b))];
    const near = taken.filter((one) => Math.abs(one.x - a.x) < a.width / 2 && one.top <= bottom && one.bottom >= top);
    let lane = 0;
    while (near.some((one) => one.lane === lane)) lane += 1;
    taken.push({ x: a.x, top, bottom, lane });
    lanes.set(at, lane);
  }
  return pairs.map(([a, b], at) => {
    const lane = lanes.get(at);
    if (lane !== undefined) {
      const out = NEAREST + APART * (lane % LANES);
      const from: Point = [a.x + a.width, height(a)];
      const to: Point = [b.x + b.width, height(b)];
      // Lanes that are used twice have their buttons at different heights.
      const part = [0.5, 0.35, 0.65][Math.floor(lane / LANES) % LANES]!;
      return curve([from, [from[0] + out, from[1]], [to[0] + out, to[1]], to], part);
    }
    const [left, right] = a.x < b.x ? [a, b] : [b, a];
    const from: Point = [left.x + left.width, height(left)];
    const to: Point = [right.x, height(right)];
    const half = Math.max((to[0] - from[0]) / 2, 0);
    // The button stays in the first gap, and does not cover a box on the way.
    const part = Math.min(0.5, gap / (3 * Math.max(to[0] - from[0], 1)));
    return curve([from, [from[0] + half, from[1]], [to[0] - half, to[1]], to], part);
  });
}
