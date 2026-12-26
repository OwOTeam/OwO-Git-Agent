// When the desks are shown solid and when flat, and how often they are drawn.

export type DeskView = 'solid' | 'flat';

/** Why the flat view is shown although nobody chose it. */
export type WhyFlat = 'narrow' | 'graphics' | 'still' | 'slow' | 'lost' | 'missing';
/** What only turns out while it is shown. */
export type GaveUp = Extract<WhyFlat, 'graphics' | 'slow' | 'lost' | 'missing'>;

/** The solid view needs so much room for its names. */
export const ROOM = 800;

interface Conditions {
  /** `null` if the user has never chosen. */
  chosen: DeskView | null;
  hasRoom: boolean;
  /** Only asked if it matters: the answer takes a moment. */
  hasGraphics: () => boolean;
  isMoving: boolean;
  gaveUp: GaveUp | null;
}

export interface Decision {
  view: DeskView;
  why: WhyFlat | null;
  /** Whether choosing the solid view would change anything. */
  canChoose: boolean;
}

/** Room and graphics cannot be wished for. About the rest, the user decides. */
export function viewOf({ chosen, hasRoom, hasGraphics, isMoving, gaveUp }: Conditions): Decision {
  const missing: WhyFlat | null = !hasRoom ? 'narrow' : gaveUp === 'graphics' || !hasGraphics() ? 'graphics' : null;
  const flat = (why: WhyFlat | null): Decision => ({ view: 'flat', why, canChoose: missing === null });
  if (chosen === 'flat') return flat(null);
  if (missing) return flat(missing);
  if (gaveUp === 'lost' || gaveUp === 'missing') return flat(gaveUp);
  if (chosen === null && !isMoving) return flat('still');
  if (chosen === null && gaveUp === 'slow') return flat('slow');
  return { view: 'solid', why: null, canChoose: true };
}

/** Names of what draws with the processor alone. */
export const isSoftware = (renderer: string) => /swiftshader|llvmpipe|softpipe|software|basic render/i.test(renderer);

/** 30 pictures a second are enough for small movements. */
export const EASY = 1000 / 30;
/** Milliseconds without the user until the small movements stop. */
export const REST = 60_000;

export interface Situation {
  /** On the screen, and not scrolled away. */
  isSeen: boolean;
  /** The room is turned, or something is on its way. */
  isBusy: boolean;
  /** Somebody does something that goes on and on, such as typing. */
  hasLoops: boolean;
  /** Milliseconds since the user touched anything. */
  idle: number;
}

/** Milliseconds from one picture to the next. `null`: only when something has changed. */
export function pictureEvery({ isSeen, isBusy, hasLoops, idle }: Situation): number | null {
  if (!isSeen) return null;
  if (isBusy) return 0;
  return hasLoops && idle < REST ? EASY : null;
}

/** Pictures that are looked at, and how few of them say anything. */
const LAST = 24;
const FEWEST = 5;
const SLOW = 55;

/** The newest of these milliseconds, together with another one. */
export const withGap = (gaps: number[], gap: number): number[] => [...gaps.slice(1 - LAST), gap];

/**
 * Whether the pictures come too slowly, by the milliseconds between them while
 * the room was turned. The slower they come, the fewer are needed to say so:
 * nobody should have to wait for many of them.
 */
export function isStuttering(gaps: number[]): boolean {
  if (gaps.length < FEWEST || gaps.reduce((all, gap) => all + gap, 0) < LAST * SLOW) return false;
  // The middle one: a single long pause means nothing.
  return gaps.toSorted((a, b) => a - b)[Math.floor(gaps.length / 2)]! > SLOW;
}
