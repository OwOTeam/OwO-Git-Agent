// Where the names stand in the solid view, so that none covers another one or
// somebody's face, as far as there is room.

import { buildOf } from './builds';
import { onScreen, type Size, type Spatial, type View } from './camera';
import type { Place } from './ways';

export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** What a name must not cover, or better not. */
export interface Seen {
  /** What must stay visible of whoever sits there. */
  face: Box;
  /** The picture on the desk that shows how it is. Covering it is a pity, but no more. */
  sign: Box;
}

export interface Plate extends Size {
  id: string;
  /** Upper left corners, the best one first. */
  wishes: [number, number][];
  /** Its lower end in the picture. What is in front is placed first. */
  near: number;
}

export interface Placed {
  left: number;
  top: number;
  /** Which of its wishes it got. */
  choice: number;
}

/** How one looks at the office. */
export interface Sight {
  view: View;
  far: number;
  size: Size;
}

const GAP = 6;

const see = ({ view, far, size }: Sight, point: Spatial) => onScreen(point, view, far, size);

/** A point beside, above and in front of the middle of a desk. */
export const from = ({ x, z, turn }: Place, right: number, y: number, near: number): Spatial => ({
  x: x + Math.cos(turn) * right + Math.sin(turn) * near,
  y,
  z: z - Math.sin(turn) * right + Math.cos(turn) * near,
});

/** Whether a desk is in the picture at all. */
export function isInView(sight: Sight, desk: Place): boolean {
  const { x, y } = see(sight, from(desk, 0, 1.6, -0.95));
  return x > 0 && y > 0 && x < sight.size.width && y < sight.size.height;
}

export function seenOf(sight: Sight, desk: Place, agent: string): Seen {
  const { sits, face, half } = buildOf(agent);
  const at = see(sight, from(desk, 0, sits + face, -0.6));
  const sign = see(sight, from(desk, -0.2, 1.4, 0.45));
  const box = (x: number, y: number, wide: number, high: number): Box => ({ left: x - wide, right: x + wide, top: y - high, bottom: y + high });
  return { face: box(at.x, at.y, half * at.scale, 0.42 * at.scale), sign: box(sign.x, sign.y, 0.5 * sign.scale, 0.3 * sign.scale) };
}

/** Above the head, where everybody looks for a name. Else a little beside it, in front of the desk, or higher. */
export function deskPlate(sight: Sight, id: string, desk: Place, agent: string, { width, height }: Size): Plate {
  const { sits, top } = buildOf(agent);
  const { face } = seenOf(sight, desk, agent);
  const head = see(sight, from(desk, 0, sits + top, -0.95));
  const foot = see(sight, from(desk, 0, 0, 0.95));
  const above = head.y - height - GAP;
  const higher = above - height - GAP;
  const beside = (face.top + face.bottom - height) / 2;
  const at = [0.5, 0.8, 0.2].map((part) => head.x - width * part) as [number, number, number];
  return {
    ...{ id, width, height, near: foot.y },
    wishes: [
      ...at.map((left): [number, number] => [left, above]),
      [foot.x - width / 2, foot.y + GAP],
      [face.left - width - GAP, beside],
      [face.right + GAP, beside],
      ...at.map((left): [number, number] => [left, higher]),
    ],
  };
}

/** The name of an area, before its front edge, where nobody sits: left, right or in the middle. Else just behind the edge. */
export function areaPlate(sight: Sight, id: string, { x, half, front }: { x: number; half: number; front: number }, { width, height }: Size): Plate {
  const edge = (side: number) => see(sight, { x: x + side, y: 0, z: front - 0.4 });
  const [left, middle, right] = [edge(-half + 0.7), edge(0), edge(half - 0.7)];
  const near = Math.max(left.y, right.y);
  return { id, width, height, near: near + 1000, wishes: [[left.x, left.y], [right.x - width, right.y], [middle.x - width / 2, middle.y], [left.x, left.y - height], [right.x - width, right.y - height]] };
}

/** The name on a room of a team that rests. */
export function roomPlate(sight: Sight, id: string, { x, z }: { x: number; z: number }, { width, height }: Size): Plate {
  const at = see(sight, { x, y: 1.75, z });
  return { id, width, height, near: at.y, wishes: [[at.x - width / 2, at.y - height], [at.x - width / 2, at.y], [at.x - width / 2, at.y - 2 * height - GAP]] };
}

/** What it costs to stand there although nothing is in the way. */
const DISTANCES = [0, 2, 2, 4, 6, 6, 5, 8, 8];
/** Nobody moves for a small advantage, or the names would jump while the office is turned. */
const STAY = 5;
const ROUNDS = 3;

const boxAt = ([left, top]: [number, number], { width, height }: Size): Box => ({ left, top, right: left + width, bottom: top + height });

/** The part of `of` that is covered, from 0 to 1. */
export function covered(of: Box, by: Box, gap = 0): number {
  const wide = Math.min(of.right, by.right + gap) - Math.max(of.left, by.left - gap);
  const high = Math.min(of.bottom, by.bottom + gap) - Math.max(of.top, by.top - gap);
  return wide > 0 && high > 0 ? (wide * high) / ((of.right - of.left) * (of.bottom - of.top)) : 0;
}

/**
 * Finds a place for every name. `taken` are other things on top of the picture,
 * and `before` the choices of the last picture.
 */
export function placePlates(plates: Plate[], seen: Seen[], room: Size, taken: Box[], before: ReadonlyMap<string, number>): Map<string, Placed> {
  const placed = new Map<string, Placed>();
  const boxes = new Map<string, Box>();
  const into = ([left, top]: [number, number], size: Size): [number, number] => [
    Math.max(GAP, Math.min(left, room.width - size.width - GAP)),
    Math.max(GAP, Math.min(top, room.height - size.height - GAP)),
  ];
  const place = (plate: Plate) => {
    const others = plates.flatMap(({ id }) => (id === plate.id ? [] : (boxes.get(id) ?? [])));
    const cost = (wish: [number, number], choice: number) => {
      const spot = into(wish, plate);
      const box = boxAt(spot, plate);
      const names = others.reduce((all, one) => all + covered(box, one, GAP / 2), 0);
      const over = taken.reduce((all, one) => all + covered(box, one), 0);
      let faces = 0;
      let signs = 0;
      for (const { face, sign } of seen) {
        faces += covered(face, box);
        signs += covered(sign, box);
      }
      const moved = Math.abs(spot[0] - wish[0]) + Math.abs(spot[1] - wish[1]);
      // A little of a name hidden is as bad as much of it.
      return (names > 0 ? 60 + names * 200 : 0) + (faces > 0.05 ? 25 + faces * 80 : 0) + over * 200 + signs * 14 + moved * 0.12 + DISTANCES[choice]! - (before.get(plate.id) === choice ? STAY : 0);
    };
    const costs = plate.wishes.map(cost);
    const choice = costs.indexOf(Math.min(...costs));
    const [left, top] = into(plate.wishes[choice]!, plate);
    placed.set(plate.id, { left, top, choice });
    boxes.set(plate.id, boxAt([left, top], plate));
  };
  // From the front to the back, and then again, now that the others stand somewhere.
  const order = plates.toSorted((a, b) => b.near - a.near || a.id.localeCompare(b.id));
  for (let round = 0; round < ROUNDS; round++) order.forEach(place);
  return placed;
}

/** Something that can be clicked in the picture, with its distance. */
export interface Target {
  id: string;
  box: Box;
  away: number;
}

/** A box around a thing of the office, of which `near` and `behind` are measured from its middle. */
export function targetOf(sight: Sight, id: string, place: Place, half: number, high: number, near: number, behind: number): Target {
  const points = [-half, half].flatMap((right) => [0, high].flatMap((y) => [near, -behind].map((deep) => see(sight, from(place, right, y, deep)))));
  const [xs, ys] = [points.map(({ x }) => x), points.map(({ y }) => y)];
  return { id, box: { left: Math.min(...xs), right: Math.max(...xs), top: Math.min(...ys), bottom: Math.max(...ys) }, away: Math.min(...points.map(({ away }) => away)) };
}

/** What is hit is what stands in front. */
export const hitAt = (targets: Target[], x: number, y: number): string | null =>
  targets.filter(({ box }) => x >= box.left && x <= box.right && y >= box.top && y <= box.bottom).sort((a, b) => a.away - b.away)[0]?.id ?? null;
