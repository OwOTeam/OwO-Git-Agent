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
  id: string;
  /** From the head down to the floor. Somebody else's name on it would look like that of whoever sits there. */
  body: Box;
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

export function seenOf(sight: Sight, id: string, desk: Place, agent: string): Seen {
  const { sits, face, half, top } = buildOf(agent);
  const [head, foot] = [see(sight, from(desk, 0, sits + top, -0.95)), see(sight, from(desk, 0, 0, 0.9))];
  const at = see(sight, from(desk, 0, sits + face, -0.6));
  const sign = see(sight, from(desk, -0.2, 1.4, 0.45));
  const box = (x: number, y: number, wide: number, high: number): Box => ({ left: x - wide, right: x + wide, top: y - high, bottom: y + high });
  const body = { left: foot.x - 1.5 * foot.scale, right: foot.x + 1.5 * foot.scale, top: head.y, bottom: foot.y };
  return { id, body, face: box(at.x, at.y, half * at.scale, 0.42 * at.scale), sign: box(sign.x, sign.y, 0.5 * sign.scale, 0.3 * sign.scale) };
}

/** Above the head, where everybody looks for a name. Else a little beside it, in front of the desk, or higher. */
export function deskPlate(sight: Sight, id: string, desk: Place, agent: string, { width, height }: Size): Plate {
  const { sits, top } = buildOf(agent);
  const { face } = seenOf(sight, id, desk, agent);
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
      [foot.x - width * 0.8, foot.y + GAP],
      [foot.x - width * 0.2, foot.y + GAP],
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
const DISTANCES = [0, 2, 2, 4, 6, 6, 5, 8, 8, 6, 6];
/** Nobody moves for a small advantage, or the names would jump while the office is turned. */
const STAY = 5;
const ROUNDS = 5;

/** The part of `of` that is covered, from 0 to 1. */
export function covered(of: Box, by: Box, gap = 0): number {
  const wide = Math.min(of.right, by.right + gap) - Math.max(of.left, by.left - gap);
  const high = Math.min(of.bottom, by.bottom + gap) - Math.max(of.top, by.top - gap);
  return wide > 0 && high > 0 ? (wide * high) / ((of.right - of.left) * (of.bottom - of.top)) : 0;
}

/** A place where a name could stand, and what that costs as long as no other name is there. */
interface Spot {
  box: Box;
  choice: number;
  cost: number;
}

function spotsOf(plate: Plate, seen: Seen[], room: Size, taken: Box[], before: number | undefined): Spot[] {
  return plate.wishes.map(([x, y], choice) => {
    const left = Math.max(GAP, Math.min(x, room.width - plate.width - GAP));
    const top = Math.max(GAP, Math.min(y, room.height - plate.height - GAP));
    const box = { left, top, right: left + plate.width, bottom: top + plate.height };
    const over = taken.reduce((all, one) => all + covered(box, one), 0);
    let [faces, signs, others] = [0, 0, 0];
    for (const { id, face, sign, body } of seen) {
      faces += covered(face, box);
      signs += covered(sign, box);
      if (id !== plate.id) others += covered(body, box);
    }
    const moved = Math.abs(left - x) + Math.abs(top - y);
    const cost = (faces > 0.05 ? 40 + faces * 120 : 0) + (over > 0 ? 200 + over * 300 : 0) + signs * 14 + others * 60 + moved * 0.12 + DISTANCES[choice]! - (before === choice ? STAY : 0);
    return { box, choice, cost };
  });
}

/**
 * Finds a place for every name. `taken` are other things on top of the picture,
 * and `before` the choices of the last picture.
 */
export function placePlates(plates: Plate[], seen: Seen[], room: Size, taken: Box[], before: ReadonlyMap<string, number>): Map<string, Placed> {
  const all = plates.map((plate) => ({ ...plate, spots: spotsOf(plate, seen, room, taken, before.get(plate.id)) }));
  const deep = all.toSorted((a, b) => b.near - a.near || a.id.localeCompare(b.id));
  const across = all.toSorted((a, b) => a.wishes[0]![0] - b.wishes[0]![0] || a.id.localeCompare(b.id));
  // Whoever comes first gets the best place. Where it is crowded, another order can be better for all.
  const attempts = [deep, deep.toReversed(), across, across.toReversed()].map(inOrder);
  const { chosen } = attempts.reduce((best, one) => (one.cost < best.cost ? one : best));
  return new Map([...chosen].map(([id, { box, choice }]) => [id, { left: box.left, top: box.top, choice }]));
}

/** One after the other, and then again, now that the others stand somewhere. */
function inOrder(plates: { id: string; spots: Spot[] }[]): { chosen: Map<string, Spot>; cost: number } {
  const chosen = new Map<string, Spot>();
  let cost = 0;
  for (let round = 0; round < ROUNDS; round++) {
    let hasChanged = false;
    cost = 0;
    for (const { id, spots } of plates) {
      let best = spots[0]!;
      let least = Infinity;
      for (const spot of spots) {
        let names = 0;
        let isClose = false;
        for (const [other, { box }] of chosen) {
          if (other === id || covered(spot.box, box, GAP / 2) === 0) continue;
          names += covered(spot.box, box);
          isClose = true;
        }
        // A little of a name hidden is nearly as bad as much of it. Side by side is only less pretty.
        const price = spot.cost + (names > 0 ? 200 + names * 300 : isClose ? 12 : 0);
        if (price < least) [best, least] = [spot, price];
      }
      if (chosen.get(id) !== best) hasChanged = true;
      chosen.set(id, best);
      cost += least;
    }
    if (!hasChanged) break;
  }
  return { chosen, cost };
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
