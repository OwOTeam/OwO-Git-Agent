// What is on its way between two desks in the solid view. Everything follows
// from how long ago it happened, so it looks the same forwards and backwards.

import type { DeskEvent } from '../../api/desks';
import { underWay } from '../desks';

/** Seconds of the user, also while a whole day is played. */
export const WALK = 1;
export const TALK = 0.9;
export const FLY = 1.3;
const LONGEST = 2 * WALK + TALK;

/** `letter`: from whoever leads. `walk`: somebody goes there and back. `brick`: work that was merged. */
export interface Move {
  kind: 'letter' | 'walk' | 'brick';
  /** The desk that is not the one that leads. */
  who: string;
  since: number;
}

export interface Arrival {
  event: DeskEvent;
  since: number;
}

export const smooth = (way: number) => {
  const part = Math.min(1, Math.max(0, way));
  return part * part * (3 - 2 * part);
};

/** Who leads whom, by their desks. */
export type Chiefs = ReadonlyMap<string, string>;

/** Between two others nothing is shown, as there is no line between them either. */
function moveOf({ event, since }: Arrival, chiefs: Chiefs): Move[] {
  const { kind, from, to } = event;
  if (kind === 'cut_off') return [];
  if (kind === 'merged') return chiefs.has(from) && since < FLY ? [{ kind: 'brick', who: from, since }] : [];
  if (to !== null && chiefs.get(to) === from) return since < FLY ? [{ kind: 'letter', who: to, since }] : [];
  return to !== null && chiefs.get(from) === to && since < LONGEST ? [{ kind: 'walk', who: from, since }] : [];
}

/** What has just come in, and how many seconds ago. */
export const movesOf = (arrivals: Arrival[], chiefs: Chiefs): Move[] => arrivals.flatMap((one) => moveOf(one, chiefs));

/** What was on its way at a moment of the past, of which `pace` seconds go by within one of now. */
export const movesAt = (events: DeskEvent[], chiefs: Chiefs, at: number, pace: number): Move[] =>
  movesOf(underWay(events, at, LONGEST * pace).map(({ event, way }) => ({ event, since: way * LONGEST })), chiefs);

/** As long as this, something that has just come in is still on its way. */
export const isUnderWay = (since: number) => since < LONGEST;

export interface Walk {
  /** 0 on its own chair, 1 beside whoever leads. */
  far: number;
  isBack: boolean;
}

function walked(since: number): Walk {
  if (since < WALK) return { far: smooth(since / WALK), isBack: false };
  if (since < WALK + TALK) return { far: 1, isBack: false };
  return { far: 1 - smooth((since - WALK - TALK) / WALK), isBack: true };
}

/** Two visits right after each other become a longer one, so nobody jumps. */
export function walkOf(who: string, moves: Move[]): Walk {
  const walks = moves.filter((move) => move.kind === 'walk' && move.who === who).map(({ since }) => walked(since));
  return walks.reduce((best, one) => (one.far > best.far ? one : best), { far: 0, isBack: false });
}

/** How far a letter or a brick has come, from 0 to 1. */
export const flown = ({ since }: Move) => smooth(since / FLY);

/** The part of the line on the floor that shines, seen from whoever leads: from and to. */
export function shining(move: Move): [number, number] {
  if (move.kind === 'letter') return [0, flown(move)];
  return [1 - (move.kind === 'brick' ? flown(move) : walked(move.since).far), 1];
}

/** The most cells that fit on the front of a desk. */
const CELLS = 10;

/**
 * The steps of its list as cells: which are lit, and how many there are. A long
 * list has fewer cells than steps; the last one is lit only when all is done.
 */
export function cellsOf(steps: [number, number] | null | undefined): { lit: number; all: number } {
  if (!steps || steps[1] < 1) return { lit: 0, all: 0 };
  const [done, all] = steps;
  if (all <= CELLS) return { lit: Math.min(done, all), all };
  return { lit: Math.floor((Math.min(done, all) / all) * CELLS), all: CELLS };
}
