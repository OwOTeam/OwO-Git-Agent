/** So far below the clouds stands the branch. */
export const LOW = -46;

/** Where the camera stands on every screen, in the order of the page. */
export interface Shot {
  eye: [number, number, number]; at: [number, number, number];
  /** Things move here all the time, on every computer. */
  live?: boolean;
  /** Below the clouds, at the branch. */
  low?: boolean;
  /** Out of focus, behind something to read. On a slow computer this picture stands still. */
  soft?: number;
  /** A window narrower than this needs more distance. */
  wide?: number;
  end?: boolean;
}

export const SHOTS: Shot[] = [
  { eye: [0, 7, 27], at: [0, 3.3, 0], live: true, wide: 1.55 },
  { eye: [0, LOW + 1, 19.5], at: [0, LOW + 1.3, 0], low: true, live: true, wide: 1.7 },
  // Behind something to read. The camera looks below the office, so that everybody sits above and beside the panels.
  { eye: [-7, 5.2, 15], at: [-0.6, -0.9, -1], soft: 0.32 },
  { eye: [1.5, 5, 14.5], at: [0, -1.1, -2], soft: 0.32 },
  { eye: [8, 5, 14.5], at: [0.8, -0.9, -0.5], soft: 0.32 },
  { eye: [0, 6.4, 17], at: [0, -1.2, 0], soft: 0.32 },
  { eye: [-5, 9, 47], at: [-9, 3.5, 0], live: true, wide: 1.5, end: true },
];

/** How long the flight from one screen to the next takes. */
export const FLIGHT = 1600;
