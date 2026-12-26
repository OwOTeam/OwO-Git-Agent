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
/** Together, the names must look so much better elsewhere before they move there. */
const CALM = 30;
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
  /** The office is being turned, or comes nearer. */
  isTurning: boolean;
}

/** The cheapest first, so that the search can end early. */
function spotsOf(plate: Plate, { seen, room, taken, mark, isTurning }: Scene, before: number | undefined): Spot[] {
  const count = plate.wishes.length;
  const wasSmall = before !== undefined && before >= count;
  const spots = [...plate.wishes, ...plate.marks].flatMap(([x, y], choice) => {
    const isSmall = choice >= count;
    // Meanwhile, a name can become a mark, but the other way round only when all stands still. Else it would flicker.
    if (isTurning && wasSmall && !isSmall) return [];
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
  return spots.sort((a, b) => a.cost - b.cost || a.choice - b.choice);
}

type Chosen = Map<string, Spot>;
type One = Plate & { spots: Spot[] };

/** What this place costs with all other names where they are. */
function priceOf(spot: Spot, id: string, chosen: Chosen, limit = Infinity): number {
  let price = spot.cost;
  for (const [other, { box }] of chosen) {
    if (price >= limit) break;
    if (other === id || covered(spot.box, box, GAP / 2) === 0) continue;
    const names = covered(spot.box, box);
    // Side by side is only less pretty.
    price += names > 0 ? COVERS * (1 + names) : 12;
  }
  return price;
}

const costOf = (chosen: Chosen) => [...chosen].reduce((all, [id, spot]) => all + priceOf(spot, id, chosen), 0);

/**
 * Finds a place for every name. `before` are the choices of the last picture.
 * They are kept unless others are clearly better. So the names come to rest:
 * with the same desks, the answer to its own answer is the same again.
 */
export function placePlates(plates: Plate[], scene: Scene, before: ReadonlyMap<string, number>): Map<string, Placed> {
  const all: One[] = plates.map((plate) => ({ ...plate, spots: spotsOf(plate, scene, before.get(plate.id)) }));
  const kept: Chosen = new Map(all.flatMap(({ id, spots }) => spots.filter(({ choice }) => choice === before.get(id)).map((spot) => [id, spot] as const)));
  const byRank = (then: (a: One, b: One) => number) => all.toSorted((a, b) => a.rank - b.rank || then(a, b) || a.id.localeCompare(b.id));
  // Whoever comes first gets the best place. Where it is crowded, another order can leave more names.
  const orders = [(a: One, b: One) => b.near - a.near, (a: One, b: One) => a.near - b.near, (a: One, b: One) => a.wishes[0]![0] - b.wishes[0]![0], (a: One, b: One) => b.wishes[0]![0] - a.wishes[0]![0]];
  // Whoever has lost the place looks for another one among those who stay.
  let best = inOrder(byRank(orders[0]!), kept);
  let least = costOf(best) - (kept.size > 0 ? CALM : 0);
  if (scene.isTurning) return placesOf(best);
  for (const order of orders) {
    // Names above every head: there is nothing better to look for.
    if (least < 0 && ![...best.values()].some(({ isSmall }) => isSmall)) break;
    const one = inOrder(byRank(order), new Map());
    const cost = costOf(one);
    if (cost < least) [best, least] = [one, cost];
  }
  return placesOf(best);
}

const placesOf = (chosen: Chosen) => new Map([...chosen].map(([id, { left, top, choice, isSmall }]): [string, Placed] => [id, { left, top, choice, isSmall }]));

/** One after the other, and then again, now that the others stand somewhere. */
function inOrder(plates: One[], start: Chosen): Chosen {
  const chosen = new Map(start);
  for (let round = 0; round < ROUNDS; round++) {
    let hasChanged = false;
    for (const { id, spots } of plates) {
      let best = spots[0]!;
      let least = Infinity;
      for (const spot of spots) {
        if (spot.cost >= least) break;
        const price = priceOf(spot, id, chosen, least);
        if (price < least) [best, least] = [spot, price];
      }
      if (chosen.get(id) !== best) hasChanged = true;
      chosen.set(id, best);
    }
    if (!hasChanged) break;
  }
  return chosen;
}
