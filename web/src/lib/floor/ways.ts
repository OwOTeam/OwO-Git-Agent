// The ways through the office: a few points, which of them are connected, and
// how somebody walks from one to the other. A new place is only a new point.

/** On the floor. `z` grows towards the viewer. */
export interface Point {
  x: number;
  z: number;
}

/** Where something stands, and how far it is turned, in radians. */
export interface Place extends Point {
  turn: number;
}

export type Curve = readonly [Point, Point, Point, Point];

/** So many steps in front of something, or behind it. */
export const ahead = ({ x, z, turn }: Place, steps: number): Point => ({ x: x + Math.sin(turn) * steps, z: z + Math.cos(turn) * steps });

export const apart = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.z - b.z);

/** A point of a curve, from 0 to 1. */
export function along([a, b, c, d]: Curve, way: number): Point {
  const rest = 1 - way;
  const mix = (of: 'x' | 'z') => rest ** 3 * a[of] + 3 * rest ** 2 * way * b[of] + 3 * rest * way ** 2 * c[of] + way ** 3 * d[of];
  return { x: mix('x'), z: mix('z') };
}

export interface Paths {
  points: Record<string, Point>;
  links: [string, string][];
}

/** The shortest way between two points. Without any it is the straight line. */
export function wayBetween({ points, links }: Paths, from: string, to: string): Point[] {
  const left = new Set(Object.keys(points));
  const far = new Map([[from, 0]]);
  const before = new Map<string, string>();
  while (left.size) {
    const here = [...left].filter((id) => far.has(id)).sort((a, b) => far.get(a)! - far.get(b)!)[0];
    if (here === undefined || here === to) break;
    left.delete(here);
    for (const [a, b] of links) {
      const next = a === here ? b : b === here ? a : null;
      if (next === null || !left.has(next)) continue;
      const length = far.get(here)! + apart(points[here]!, points[next]!);
      if (length >= (far.get(next) ?? Infinity)) continue;
      far.set(next, length);
      before.set(next, here);
    }
  }
  if (!before.has(to)) return [points[from]!, points[to]!];
  const way = [points[to]!];
  for (let at = before.get(to); at !== undefined; at = before.get(at)) way.unshift(points[at]!);
  return way;
}

/** The point after so many steps. */
function after(way: Point[], steps: number): Point {
  let left = steps;
  for (let at = 1; at < way.length; at++) {
    const [a, b] = [way[at - 1]!, way[at]!];
    const length = apart(a, b);
    if (left <= length && length > 0) return { x: a.x + ((b.x - a.x) * Math.max(0, left)) / length, z: a.z + ((b.z - a.z) * Math.max(0, left)) / length };
    left -= length;
  }
  return way.at(-1)!;
}

/** Nobody turns on the spot: corners are cut within so many steps. */
const ROUND = 0.9;
const SAMPLES = [-1, -0.5, 0, 0.5, 1];

/** Where somebody is on a way, from 0 to 1, and where the walk leads to. */
export function walking(way: Point[], part: number): Place {
  const length = way.reduce((all, point, at) => (at ? all + apart(way[at - 1]!, point) : 0), 0);
  const steps = length * Math.min(1, Math.max(0, part));
  // The corners at the ends are not cut, so that it begins and ends where it should.
  const reach = Math.min(ROUND, steps, length - steps);
  const points = SAMPLES.map((one) => after(way, steps + one * reach));
  const middle = (of: 'x' | 'z') => points.reduce((all, point) => all + point[of], 0) / points.length;
  const [back, front] = [after(way, Math.max(0, steps - 0.4)), after(way, Math.min(length, steps + 0.4))];
  return { x: middle('x'), z: middle('z'), turn: Math.atan2(front.x - back.x, front.z - back.z) };
}
