// Which place every name in the solid view gets. There is one rule for all of
// them: a name covers nothing that has to be seen. Where it would, only a mark
// is left of it, which unfolds when somebody points at it.

import type { Size } from './camera';
import { GAP, type Box, type Plate, type Seen } from './plates';

export interface Placed {
  left: number;
  top: number;
  /** Which of its places it got, those of the mark after those of the name. */
  choice: number;
  /** Only the mark has room. */
  isSmall: boolean;
}

/** What a place costs although nothing is in the way: the first ones look best. */
const LATER = 1.5;
/** Nobody moves for a small advantage, or the names would jump while the office is turned. */
const STAY = 5;
/** A mark needs this much more room to become a name again, or it would flicker. */
const SPARE = 5;
/** A name that had to be moved further into the picture than this stands beside nothing. */
const SHIFT = 40;
/** So much of the floor around a desk may be under the name of somebody else. */
const EDGE = 0.06;
/** What it costs to be a mark, by rank. Covering something costs more than any of them. */
const FOLDED = [400, 200, 100, 80];
const COVERS = 1000;
const ROUNDS = 5;

/** The part of `of` that is covered, from 0 to 1. */
export function covered(of: Box, by: Box, gap = 0): number {
  const wide = Math.min(of.right, by.right + gap) - Math.max(of.left, by.left - gap);
  const high = Math.min(of.bottom, by.bottom + gap) - Math.max(of.top, by.top - gap);
  return wide > 0 && high > 0 ? (wide * high) / ((of.right - of.left) * (of.bottom - of.top)) : 0;
}

/** A place where a name or its mark could stand, and what that costs as long as no other name is there. */
interface Spot extends Placed {
  box: Box;
  cost: number;
}

interface Scene {
  seen: Seen[];
  room: Size;
  /** Other things on top of the picture. */
  taken: Box[];
  mark: Size;
}

function spotsOf(plate: Plate, { seen, room, taken, mark }: Scene, before: number | undefined): Spot[] {
  const count = plate.wishes.length;
  const wasSmall = before !== undefined && before >= count;
  return [...plate.wishes, ...plate.marks].flatMap(([x, y], choice) => {
    const isSmall = choice >= count;
    const { width, height } = isSmall ? mark : plate;
    const left = Math.max(GAP, Math.min(x, room.width - width - GAP));
    const top = Math.max(GAP, Math.min(y, room.height - height - GAP));
    const box = { left, top, right: left + width, bottom: top + height };
    const moved = Math.abs(left - x) + Math.abs(top - y);
    const gap = wasSmall && !isSmall ? SPARE : 0;
    let hidden = 0;
    for (const one of taken) hidden += covered(one, box, gap);
    let signs = 0;
    for (const { id, figure, body, sign } of seen) {
      hidden += covered(figure, box, gap);
      const floor = id === plate.id ? 0 : covered(body, box, gap);
      if (floor > EDGE) hidden += floor;
      signs += covered(sign, box);
    }
    if (!isSmall && (hidden > 0 || moved > SHIFT)) return [];
    const later = (isSmall ? choice - count : choice) * LATER;
    const cost = (isSmall ? FOLDED[plate.rank]! : 0) + (hidden > 0 ? COVERS * (1 + hidden) : 0) + signs * 14 + moved * 0.12 + later - (before === choice ? STAY : 0);
    return [{ left, top, choice, isSmall, box, cost }];
  });
}

/**
 * Finds a place for every name. `before` are the choices of the last picture.
 */
export function placePlates(plates: Plate[], scene: Scene, before: ReadonlyMap<string, number>): Map<string, Placed> {
  const all = plates.map((plate) => ({ ...plate, spots: spotsOf(plate, scene, before.get(plate.id)) }));
  type One = (typeof all)[number];
  const byRank = (then: (a: One, b: One) => number) => all.toSorted((a, b) => a.rank - b.rank || then(a, b) || a.id.localeCompare(b.id));
  // Whoever comes first gets the best place. Where it is crowded, another order can leave more names.
  const orders = [(a: One, b: One) => b.near - a.near, (a: One, b: One) => a.near - b.near, (a: One, b: One) => a.wishes[0]![0] - b.wishes[0]![0], (a: One, b: One) => b.wishes[0]![0] - a.wishes[0]![0]];
  let best: Attempt | null = null;
  for (const order of orders) {
    const one = inOrder(byRank(order));
    if (!best || one.cost < best.cost) best = one;
    if (![...best.chosen.values()].some(({ isSmall }) => isSmall)) break;
  }
  return new Map([...best!.chosen].map(([id, { left, top, choice, isSmall }]) => [id, { left, top, choice, isSmall }]));
}

interface Attempt {
  chosen: Map<string, Spot>;
  cost: number;
}

/** One after the other, and then again, now that the others stand somewhere. */
function inOrder(plates: { id: string; spots: Spot[] }[]): Attempt {
  const chosen = new Map<string, Spot>();
  let cost = 0;
  for (let round = 0; round < ROUNDS; round++) {
    let hasChanged = false;
    cost = 0;
    for (const { id, spots } of plates) {
      let best = spots[0]!;
      let least = Infinity;
      for (const spot of spots) {
        let price = spot.cost;
        for (const [other, { box }] of chosen) {
          if (price >= least) break;
          if (other === id || covered(spot.box, box, GAP / 2) === 0) continue;
          const names = covered(spot.box, box);
          // Side by side is only less pretty.
          price += names > 0 ? COVERS * (1 + names) : 12;
        }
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
