// Where somebody is at a moment: at the door, on the way, on the chair or beside
// whoever leads. It follows from the times alone, forwards and backwards.

import { buildOf } from './builds';
import { smooth, type Walk } from './moves';
import { walking, type Place, type Point } from './ways';

/** Seconds of the user: from the door to the chair, and until the lamp is on. */
export const WALK_IN = 1.6;
export const SETTLE = 0.4;
/** An area is there before whoever leads it comes in. */
export const OPENS = 0.5;
/** Between two who come at the same time, and the longest anybody waits at the door. */
const GAP = 0.35;
const QUEUE = 3;

/** When everybody comes through the door, by when they are due: one after the other. */
export function startsOf(due: number[]): number[] {
  const starts = due.map(() => 0);
  let last = -Infinity;
  for (const at of due.map((_, one) => one).sort((a, b) => due[a]! - due[b]! || a - b)) {
    // With very many at once they come closer together, but the last one is not late.
    last = Math.max(due[at]!, Math.min(last + GAP, due[at]! + QUEUE));
    starts[at] = last;
  }
  return starts;
}

export interface Comer {
  id: string;
  /** The area it belongs to. `null` for a single desk. */
  area: string | null;
  /** When it was heard of first, in seconds of the user. `-Infinity`: it was there before. */
  came: number;
}

/** When everybody comes in, and when every area opens: before the first of its people, and that is whoever leads. */
export function comingsOf(people: Comer[]): { starts: Map<string, number>; opens: Map<string, number> } {
  const opens = new Map<string, number>();
  for (const { area, came } of people) if (area !== null) opens.set(area, Math.min(opens.get(area) ?? Infinity, came));
  const starts = startsOf(people.map(({ area, came }) => (area === null ? came : Math.max(came, opens.get(area)! + OPENS))));
  return { starts: new Map(people.map(({ id }, at) => [id, starts[at]!])), opens };
}

export type Deed = 'sit' | 'walk' | 'stand';

export interface Whereabouts extends Place {
  /** Above the floor. */
  y: number;
  deed: Deed;
  /** Not in the office. */
  isAway: boolean;
  /** The lamp and the screen at the desk, from 0 to 1. */
  light: number;
}

export interface Times {
  /** Seconds since it came in through the door. `Infinity` if it was there before. */
  since: number;
  /** Seconds since it got up to leave, or `null`. */
  left: number | null;
}

export interface Roads {
  /** From the door to the chair. */
  way: Point[];
  /** From the chair to whoever leads. */
  visit: Point[];
  /** Where it looks when it stands there. */
  host: Point | null;
}

/** The last part of the way is the step onto the chair. */
const SIT_DOWN = 0.88;

function onTheWay(way: Point[], part: number, turn: number, sits: number): Whereabouts {
  const place = walking(way, part);
  const down = smooth((part - SIT_DOWN) / (1 - SIT_DOWN));
  const facing = place.turn + Math.atan2(Math.sin(turn - place.turn), Math.cos(turn - place.turn)) * down;
  return { x: place.x, z: place.z, turn: facing, y: sits * down, deed: part < 1 ? 'walk' : 'sit', isAway: false, light: 0 };
}

/** The one answer to where somebody is and what it does there. */
export function placeOf(agent: string, chair: Place, { since, left }: Times, { way, visit, host }: Roads, walk: Walk): Whereabouts {
  const { sits } = buildOf(agent);
  const away: Whereabouts = { ...chair, y: 0, deed: 'stand', isAway: true, light: 0 };
  if (left !== null) {
    if (left >= WALK_IN) return away;
    const place = onTheWay(way, 1 - smooth(left / WALK_IN), chair.turn, sits);
    return { ...place, turn: left < 0.1 ? chair.turn : place.turn + Math.PI, deed: 'walk' };
  }
  if (since < 0) return away;
  if (since < WALK_IN) return onTheWay(way, smooth(since / WALK_IN), chair.turn, sits);
  const light = smooth((since - WALK_IN) / SETTLE);
  if (walk.far === 0) return { ...chair, y: sits, deed: 'sit', isAway: false, light };
  // The way begins on the chair, so the first part of it is the step down.
  const place = walking(visit, walk.far);
  const down = smooth(walk.far / (1 - SIT_DOWN));
  const turn = walk.far > 0.93 && host ? Math.atan2(host.x - place.x, host.z - place.z) : place.turn + (walk.isBack ? Math.PI : 0);
  return { x: place.x, z: place.z, turn, y: sits * (1 - down), deed: walk.far < 1 ? 'walk' : 'stand', isAway: false, light };
}
