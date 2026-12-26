// How the owl says thank you for a star. Only places and times: nothing in here
// draws, so all of it can be tested. Every track ends with the picture that is
// drawn without any movement. So whoever has motion switched off, or skips it,
// sees the same.

/** Milliseconds from the first jump until everything is still. */
export const PLAY = 2500;
/** So long the last picture stays, to be read. */
export const STAY = 2700;
/** Down and away. */
export const LEAVE = 320;

/** A place in the window, in pixels: the middle of something, and its width. */
export interface Spot {
  x: number;
  y: number;
  size: number;
}

/** The drawing has the measures of the logo: 128 by 128. Here the owl holds the star. */
export const HUG = { x: 64, y: 94 };
/** From the middle of the star to its points. */
export const STAR = 19;
/** The owl stands on this line of the drawing. It is the lower edge of the window. */
export const EDGE = 114;

export interface Places {
  /** The star on the button. */
  from: Spot;
  /** Where the owl will hold it. */
  hug: { x: number; y: number };
  /** How far up it flies, right above the owl. */
  top: number;
  /** Pixels for one step of the drawing. */
  unit: number;
}

/** One part of the drawing, named by its `data-part`, for the whole time. */
export interface Track {
  part: string;
  frames: Keyframe[];
}

/** The star hangs in the air, bursts, falls, and is caught. */
const [HANG, BURST, FALL, CATCH] = [820, 880, 1120, 1480];

/** Small ones around the large one: where to, how large, how late, and how they turn. Placed by hand, so none hides another. */
const SPARKS = [
  { x: -60, y: -14, size: 0.36, late: 30, turn: -40 },
  { x: -38, y: -45, size: 0.24, late: 0, turn: 30 },
  { x: 5, y: -61, size: 0.4, late: 20, turn: -20 },
  { x: 43, y: -39, size: 0.26, late: 50, turn: 45 },
  { x: 63, y: -6, size: 0.38, late: 10, turn: 25 },
  { x: -29, y: 23, size: 0.2, late: 60, turn: 60 },
  { x: 31, y: 27, size: 0.23, late: 40, turn: -50 },
];
export const SPARK_COUNT = SPARKS.length;

const round = (value: number) => Math.round(value * 100) / 100;
const go = (x: number, y: number) => ({ transform: `translate(${round(x)}px, ${round(y)}px)` });
const spin = (angle: number, wide: number, high = wide) => ({ transform: `rotate(${angle}deg) scale(${round(wide)}, ${round(high)})` });
const sway = (down: number, angle: number, wide: number, high: number) => ({ transform: `translateY(${down}px) rotate(${angle}deg) scale(${wide}, ${high})` });
const swing = (angle: number) => ({ transform: `rotate(${angle}deg)` });
const lid = (closed: number) => ({ transform: `scaleY(${closed})` });
const STILL = sway(0, 0, 1, 1);

/** How it looks at a moment, and how it goes on from there. */
type Moment = [at: number, look: Keyframe, how?: string];
const track = (part: string, moments: Moment[]): Track => ({
  part,
  frames: moments.map(([at, look, easing = 'linear']) => ({ ...look, offset: at / PLAY, easing })),
});

/** Slower and slower, as whatever flies up, and faster and faster on the way down. */
const RISE = 'cubic-bezier(.12, .7, .3, 1)';
const DROP = 'cubic-bezier(.5, 0, .85, .55)';
const SOFT = 'ease-in-out';

export function scoreOf({ from, hug, top, unit }: Places): Track[] {
  const [x, y, peak] = [(from.x - hug.x) / unit, (from.y - hug.y) / unit, (top - hug.y) / unit];
  /** As large as on the button. */
  const small = from.size / (2 * STAR * unit);
  /** The owl looks where the star comes from. */
  const side = Math.sign(x) * 4;
  return [
    // The star crouches on the button, jumps, and flies in an arc: evenly to the side, but not upwards.
    track('across', [[0, go(x, 0)], [160, go(x, 0), 'cubic-bezier(.35, 0, .6, 1)'], [HANG, go(0, 0)], [PLAY, go(0, 0)]]),
    track('up', [
      [0, go(0, y), 'ease-out'],
      [90, go(0, y + 7 * small), 'ease-in'],
      [160, go(0, y), RISE],
      [HANG, go(0, peak), SOFT],
      [970, go(0, peak - 5), SOFT],
      [FALL, go(0, peak), DROP],
      [CATCH, go(0, 0)],
      [PLAY, go(0, 0)],
    ]),
    track('turn', [
      [0, spin(720, small), 'ease-out'],
      [90, spin(720, small * 1.3, small * 0.7), 'ease-in'],
      [160, spin(720, small * 0.85, small * 1.25), 'cubic-bezier(.3, .2, .5, 1)'],
      [HANG, spin(360, 1), 'ease-in'],
      [BURST, spin(360, 1.4), 'ease-out'],
      [990, spin(360, 0.92), SOFT],
      [FALL, spin(360, 1)],
      [CATCH, spin(0, 1)],
      [2200, spin(0, 1), SOFT],
      [2330, spin(0, 1.13), SOFT],
      [PLAY, spin(0, 1)],
    ]),
    ...SPARKS.map(({ x: right, y: down, size, late, turn }, at) => {
      const place = (part: number, fallen: number, angle: number, scale: number, opacity: number) => ({
        transform: `translate(${round(right * part)}px, ${round(peak + down * part + fallen)}px) rotate(${angle}deg) scale(${round(scale)})`,
        opacity,
      });
      return track(`spark-${at}`, [
        [0, place(0, 0, 0, 0, 0)],
        [BURST - 1, place(0, 0, 0, 0, 0)],
        [BURST + late, place(0.15, 0, 0, size / 2, 1), 'cubic-bezier(.1, .6, .3, 1)'],
        [1230 + late, place(1, 0, turn, size, 1), DROP],
        [1780 + late, place(1.12, 34, turn * 2, size * 0.7, 0)],
        [PLAY, place(1.12, 34, turn * 2, size * 0.7, 0)],
      ]);
    }),
    // The owl looks over the edge, ducks, and jumps up to the star with its wings wide open.
    track('rise', [
      [0, go(0, 95)],
      [560, go(0, 95), 'cubic-bezier(.2, .9, .3, 1.2)'],
      [800, go(0, 43)],
      [1240, go(0, 43), 'ease-in'],
      [1340, go(0, 50), RISE],
      [CATCH, go(0, -9), SOFT],
      [1600, go(0, 0)],
      [PLAY, go(0, 0)],
    ]),
    track('wing', [[0, swing(0)], [1300, swing(0), 'ease-out'], [1430, swing(150)], [1465, swing(150), 'cubic-bezier(.4, 0, .3, 1)'], [1620, swing(-9), SOFT], [1740, swing(0)], [PLAY, swing(0)]]),
    // The star has weight: it presses the owl down on its feet. Both come up again, and rock once from side to side.
    track('all', [
      [0, STILL],
      [CATCH, STILL, 'ease-out'],
      [1590, sway(0, 0, 1.09, 0.85), SOFT],
      [1730, sway(-5, 0, 0.97, 1.05), SOFT],
      [1860, STILL],
      [1980, STILL, SOFT],
      [2130, sway(0, -4, 1, 1), SOFT],
      [2320, sway(0, 3, 1, 1), SOFT],
      [PLAY, STILL],
    ]),
    track('look', [[0, go(0, 0)], [680, go(0, 0), SOFT], [780, go(side, -3), SOFT], [900, go(0, -5)], [1150, go(0, -5), SOFT], [CATCH, go(0, 4)], [2080, go(0, 4), SOFT], [2200, go(0, 0)], [PLAY, go(0, 0)]]),
    // It blinks at the burst, and closes its eyes for joy.
    track('lid', [[0, lid(0)], [980, lid(0)], [1030, lid(1)], [1090, lid(0)], [1500, lid(0)], [1580, lid(1)], [2080, lid(1)], [2180, lid(0)], [PLAY, lid(0)]]),
    track('blush', [[0, { opacity: 0 }], [1500, { opacity: 0 }], [1720, { opacity: 1 }], [PLAY, { opacity: 1 }]]),
    track('words', [
      [0, { opacity: 0, transform: 'translate(-12px, 14px) scale(.6)' }],
      [1560, { opacity: 0, transform: 'translate(-12px, 14px) scale(.6)' }, 'cubic-bezier(.2, .8, .3, 1)'],
      [1780, { opacity: 1, transform: 'translate(0px, -2px) scale(1.04)' }, SOFT],
      [1900, { opacity: 1, transform: 'translate(0px, 0px) scale(1)' }],
      [PLAY, { opacity: 1, transform: 'translate(0px, 0px) scale(1)' }],
    ]),
  ];
}
