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
const BUTTON = 24;
const APART = 35;
/** As many fit between two columns. */
const LANES = 3;
/** Where a button may lie on its line, the best place first. */
const PLACES = [0.5, 0.42, 0.58, 0.34, 0.66, 0.26, 0.74, 0.18, 0.82, 0.1, 0.9];

type Curve = [Point, Point, Point, Point];

/** A point of a curve, `part` of the way along. */
function along([a, b, c, d]: Curve, part: number) {
  const rest = 1 - part;
  const mix = (axis: 0 | 1) => rest ** 3 * a[axis] + 3 * rest ** 2 * part * b[axis] + 3 * rest * part ** 2 * c[axis] + part ** 3 * d[axis];
  return { x: mix(0), y: mix(1) };
}

const bent = (from: Point, to: Point, out: number, into: number): Curve => [from, [from[0] + out, from[1]], [to[0] + into, to[1]], to];

function straight(from: Point, to: Point): Curve {
  const between = (part: number): Point => [from[0] + (to[0] - from[0]) * part, from[1] + (to[1] - from[1]) * part];
  return [from, between(1 / 3), between(2 / 3), to];
}

const written = (value: number) => Math.round(value * 10) / 10;

/** In two halves, so that an arrow can stand in the middle. */
function drawn(curve: Curve, isStraight: boolean) {
  const [a, b, c, d] = curve.map((point) => point.map(written).join(' '));
  if (!isStraight) return `M ${a} C ${b}, ${c}, ${d}`;
  const { x, y } = along(curve, 0.5);
  return `M ${a} L ${written(x)} ${written(y)} L ${d}`;
}

/**
 * How the boxes are placed. In a `tree`, lines keep below the middle, where
 * those of the tree arrive. In `columns`, they start in the middle. `free` ones
 * go straight from one center to the other, below the boxes.
 */
export type Manner = 'tree' | 'columns' | 'free';

export interface Way {
  ends: [Box, Box];
  /** It needs a place for one. */
  button: boolean;
}

/** Two boxes in one column are connected around their right side, each line in a lane of its own. */
function lanesOf(ways: Way[], height: (box: Box) => number): Map<number, number> {
  const taken: { x: number; top: number; bottom: number; lane: number }[] = [];
  const lanes = new Map<number, number>();
  const length = (at: number) => Math.abs(ways[at]!.ends[0].y - ways[at]!.ends[1].y);
  const isBeside = ([a, b]: [Box, Box]) => Math.abs(a.x - b.x) < Math.min(a.width, b.width) / 2;
  // The short ones first, so that the long ones lead around them.
  const order = ways.flatMap(({ ends }, at) => (isBeside(ends) ? [at] : []));
  for (const at of order.sort((one, other) => length(one) - length(other))) {
    const [a, b] = ways[at]!.ends;
    const [top, bottom] = [Math.min(height(a), height(b)), Math.max(height(a), height(b))];
    const near = taken.filter((one) => Math.abs(one.x - a.x) < a.width / 2 && one.top <= bottom && one.bottom >= top);
    let lane = 0;
    while (near.some((one) => one.lane === lane)) lane += 1;
    taken.push({ x: a.x, top, bottom, lane });
    lanes.set(at, lane);
  }
  return lanes;
}

/** Lines between boxes. `boxes` are all of them: no button lies on one, as long as there is another place. */
export function routes(ways: Way[], boxes: Box[], manner: Manner): Route[] {
  const height = (box: Box) => box.y + (manner === 'tree' ? box.height - Math.min(16, box.height / 4) : box.height / 2);
  const lanes = manner === 'free' ? new Map<number, number>() : lanesOf(ways, height);
  const curves = ways.map(({ ends: [a, b] }, at): Curve => {
    if (manner === 'free') return straight([a.x + a.width / 2, height(a)], [b.x + b.width / 2, height(b)]);
    const lane = lanes.get(at);
    if (lane !== undefined) {
      const out = BUTTON + APART * (lane % LANES);
      return bent([a.x + a.width, height(a)], [b.x + b.width, height(b)], out, out);
    }
    const [left, right] = a.x < b.x ? [a, b] : [b, a];
    const half = Math.max((right.x - left.x - left.width) / 2, 0);
    return bent([left.x + left.width, height(left)], [right.x, height(right)], half, -half);
  });
  const near = BUTTON / 2 + 2;
  const isOn = ({ x, y }: Route['at'], box: Box) =>
    x > box.x - near && x < box.x + box.width + near && y > box.y - near && y < box.y + box.height + near;
  const buttons: Route['at'][] = [];
  return ways.map(({ button }, at) => {
    const curve = curves[at]!;
    const places = PLACES.map((part) => along(curve, part));
    const isFree = (place: Route['at']) =>
      !boxes.some((box) => isOn(place, box)) && buttons.every((other) => Math.hypot(other.x - place.x, other.y - place.y) > BUTTON + 2);
    const place = (button && places.find(isFree)) || places[0]!;
    if (button) buttons.push(place);
    return { line: drawn(curve, manner === 'free'), at: place };
  });
}
