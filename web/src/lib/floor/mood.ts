// The face of somebody, as a few numbers. Whoever draws it does not know why.

import type { SeatState } from '../desks';

export interface Mood {
  /** From -1, low, to 1, high. 0 shows none. */
  brows: number;
  /** Knitted, from 0 to 1. */
  frown: number;
  /** 0 is shut, 1 is open. */
  eyes: number;
  /** Where the eyes look: to the right and up, from -1 to 1. */
  gaze: readonly [number, number];
  /** From -1, corners down, to 1, a smile. */
  mouth: number;
  /** The head to the front and to the side, in radians. */
  nod: number;
  tilt: number;
}

const CALM: Mood = { brows: 0, frown: 0, eyes: 1, gaze: [0, 0], mouth: 1, nod: 0, tilt: 0 };

const MOODS: Record<SeatState, Mood> = {
  working: { ...CALM, gaze: [0, -0.4], nod: 0.05 },
  in_line: { ...CALM, mouth: 0.3 },
  your_turn: { ...CALM, brows: 0.8, mouth: 0.4 },
  done: CALM,
  halted: { ...CALM, eyes: 0, mouth: 0.2 },
  failed: { ...CALM, frown: 1, eyes: 0.75, gaze: [0, -0.8], mouth: -0.8, nod: 0.2 },
  unclear: { ...CALM, eyes: 0, mouth: 0, nod: 0.28, tilt: 0.08 },
  absent: { ...CALM, eyes: 0 },
};

/** Real states only: nobody frowns for show. */
export const moodOf = (state: SeatState): Mood => MOODS[state];

/** A blink, as part of the time that somebody is awake. Everybody has a moment of its own. */
export const isBlinking = (time: number, own: number) => (time + own * 1.7) % 4.4 < 0.13;
