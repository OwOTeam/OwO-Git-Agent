/** So far below the clouds stands the branch. */
export const LOW = -46;

/** Where the camera stands on every screen, in the order of the page. */
export interface Shot {
  eye: [number, number, number]; at: [number, number, number];
  /** Things move here all the time. Other screens show a picture that stands still. */
  live?: boolean;
  /** Below the clouds, at the branch. */
  low?: boolean;
  /** Out of focus, behind something to read. */
  soft?: number;
  /** A window narrower than this needs more distance. */
  wide?: number;
  end?: boolean;
}

export const SHOTS: Shot[] = [
  { eye: [0, 7, 27], at: [0, 3.3, 0], live: true, wide: 1.55 },
  { eye: [0, LOW + 1, 19.5], at: [0, LOW + 1.3, 0], low: true, live: true, wide: 1.7 },
  { eye: [9, LOW + 1.5, 9], at: [5.5, LOW - 0.4, 0], low: true, soft: 1 },
  { eye: [-1.5, 3.2, 2], at: [-2.3, 1.9, -6], soft: 1 },
  { eye: [5.5, 3, 10], at: [2.8, 1.3, 2.4], soft: 1 },
  { eye: [-9, 5, 11], at: [0, 1, 0], soft: 1 },
  { eye: [-5, 9, 47], at: [-9, 3.5, 0], live: true, wide: 1.5, end: true },
];

/** How long the flight from one screen to the next takes. */
export const FLIGHT = 1600;
