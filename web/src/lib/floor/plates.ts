// Where a name could stand in the solid view: around its desk, its area or its
// room. Which of these places it gets is decided in `places.ts`.

import { buildOf } from './builds';
import { onScreen, type Size, type Spatial, type View } from './camera';
import type { Place } from './ways';

export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** A desk in the picture, for the names that must keep off it. */
export interface Seen {
  id: string;
  /** From the head down to the floor. Somebody else's name on it would look like that of whoever sits there. */
  body: Box;
  /** Head and chest of whoever sits there. No name lies on them, not even their own. */
  figure: Box;
  /** The picture on the desk that shows how it is. Covering it is a pity, but no more. */
  sign: Box;
}

type Corner = [left: number, top: number];

export interface Plate extends Size {
  id: string;
  /** Upper left corners of the name, the best one first. */
  wishes: Corner[];
  /** The same for the mark that is left of a name without room. */
  marks: Corner[];
  /** Its lower end in the picture. */
  near: number;
  /** Who keeps the name where there is not enough room for all: 0 before 1. */
  rank: number;
}

/** What is known of a name before it has a place. */
export interface Label {
  id: string;
  size: Size;
  mark: Size;
  rank: number;
}

/** How one looks at the office. */
export interface Sight {
  view: View;
  far: number;
  size: Size;
}

export const GAP = 6;
/** A mark is closer to its desk than a name, or nobody could tell whose it is. */
const CLOSE = 3;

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
  const [wide, high] = [half * at.scale, 0.55 * at.scale];
  return {
    id,
    body: { left: foot.x - 1.5 * foot.scale, right: foot.x + 1.5 * foot.scale, top: head.y, bottom: foot.y },
    figure: { left: at.x - wide, right: at.x + wide, top: head.y, bottom: at.y + high },
    sign: { left: sign.x - 0.5 * sign.scale, right: sign.x + 0.5 * sign.scale, top: sign.y - 0.3 * sign.scale, bottom: sign.y + 0.3 * sign.scale },
  };
}

/** Above the head, where everybody looks for a name. Else beside it, in front of the desk, or higher. */
export function deskPlate(sight: Sight, desk: Place, agent: string, { id, size: { width, height }, mark, rank }: Label): Plate {
  const { figure, body } = seenOf(sight, id, desk, agent);
  const [head, foot] = [(figure.left + figure.right) / 2, (body.left + body.right) / 2];
  const above = figure.top - height - GAP;
  const below = body.bottom + GAP;
  const beside = (figure.top + figure.bottom - height) / 2;
  const row = (middle: number, top: number, parts: number[]) => parts.map((part): Corner => [middle - width * part, top]);
  const small = (middle: number, top: number): Corner => [middle - mark.width / 2, top];
  const level = (figure.top + figure.bottom - mark.height) / 2;
  const low = body.bottom - mark.height;
  return {
    ...{ id, width, height, rank, near: body.bottom },
    wishes: [
      ...row(head, above, [0.5, 0.8, 0.2]),
      ...row(foot, below, [0.5]),
      [figure.left - width - GAP, beside],
      [figure.right + GAP, beside],
      ...row(head, above - GAP - height, [0.5, 0.8, 0.2]),
      ...row(foot, below, [0.8, 0.2]),
      [body.left - width - GAP, low],
      [body.right + GAP, low],
    ],
    marks: [
      small(head, figure.top - mark.height - CLOSE),
      [figure.right + CLOSE, level],
      [figure.left - mark.width - CLOSE, level],
      [body.right - mark.width, low],
      [body.left, low],
      small(foot, low),
      small(foot, body.bottom + CLOSE),
    ],
  };
}

/** The name of an area, before its front edge, where nobody sits: left, right or in the middle. Else just behind the edge. */
export function areaPlate(sight: Sight, { x, half, front }: { x: number; half: number; front: number }, { id, size: { width, height }, mark, rank }: Label): Plate {
  const edge = (side: number) => see(sight, { x: x + side * (half - 0.7), y: 0, z: front - 0.4 });
  const row = (sides: number[], wide: number, down: number) => sides.map((side): Corner => [edge(side).x - (wide * (side + 1)) / 2, edge(side).y + down]);
  const rows = (sides: number[], wide: number, high: number) => [0, -1, 1, -2, -3].flatMap((down) => row(sides, wide, down * (high + CLOSE)));
  return { ...{ id, width, height, rank }, near: Math.max(edge(-1).y, edge(1).y), wishes: rows([-1, 1, 0, -0.5, 0.5], width, height), marks: rows([-1, 1, 0, -0.5, 0.5, -0.75, 0.75, -0.25, 0.25], mark.width, mark.height) };
}

/** The name on a room of a team that rests. */
export function roomPlate(sight: Sight, { x, z }: { x: number; z: number }, { id, size, mark, rank }: Label): Plate {
  const at = see(sight, { x, y: 1.75, z });
  const around = ({ width, height }: Size): Corner[] => [-height, 0, -2 * height - GAP].flatMap((down) => [0.5, 0.8, 0.2].map((part): Corner => [at.x - width * part, at.y + down]));
  return { ...{ id, ...size, rank }, near: at.y, wishes: around(size), marks: around(mark) };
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
