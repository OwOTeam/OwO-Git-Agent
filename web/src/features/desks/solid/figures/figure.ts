import { Object3D } from 'three';
import type { Mood } from '../../../../lib/floor/mood';
import { put, type Stock } from '../stock';

/** What a figure is made with. */
export interface Palette {
  stock: Stock;
  /** The colour of its seat. */
  tint: string;
  isLead: boolean;
}

/** `time` is `null` when nothing moves by itself. */
export type Deed = (time: number | null) => void;

/**
 * Somebody in the office. The scene only knows this and never asks which kind
 * it is, so a new kind is a new file and a line in `index.ts`.
 */
export interface Figure {
  /** It stands at the origin and looks to the front. */
  root: Object3D;
  face: (mood: Mood) => void;
  /** Shows a paper in its hands, or nothing. */
  carry: (isPaper: boolean) => void;
  /** Hands down, on a chair. */
  sit: Deed;
  /** Hands on the keys. */
  type: Deed;
  walk: Deed;
  stand: Deed;
  /** One arm up: it wants something from you. */
  wave: Deed;
  /** Hands in front, around what it carries. */
  hold: Deed;
  dispose: () => void;
}

export type Build = (palette: Palette) => Figure;

/** Where the parts are that all figures have. */
export interface Frame {
  arms: { side: number; high: number; near: number };
  eyes: { high: number; near: number; apart: number; size: number; colour: string; shines?: boolean };
  /** Without one, the mouth is not shown. */
  mouth?: { high: number; near: number; wide: number };
  /** Where the paper is held. */
  hands: { high: number; near: number };
  headphones?: { high: number; wide: number; flat: number };
}

const PARTS = 5;
const DARK = 'var(--p-ink)';

/**
 * Everything that all kinds have in common: arms, feet, eyes, brows, a mouth and
 * the ways to move them. `shape` puts the body itself into its place.
 */
export function makeFigure({ stock, tint, isLead }: Palette, frame: Frame, shape: (body: Object3D) => void): Figure {
  const root = new Object3D();
  const body = put(root, new Object3D());
  shape(body);
  const { eyes, mouth, arms, hands, headphones } = frame;

  const look = put(body, new Object3D(), 0, eyes.high, eyes.near);
  const lids = [-1, 1].map((side) => put(look, stock.ball(eyes.size, eyes.colour, eyes.shines ? 'plain' : 'smooth'), side * eyes.apart));
  const brows = [-1, 1].map((side) => put(look, stock.bar(eyes.size * 2.7, eyes.size * 0.55, 0.03, eyes.colour, 'smooth'), side * eyes.apart, eyes.size * 2.4, 0.01));
  const lips = mouth ? Array.from({ length: PARTS }, () => put(body, stock.bar(1, 1, 1, eyes.colour, 'smooth'))) : [];

  const [left, right] = [-1, 1].map((side) => {
    const arm = put(body, new Object3D(), side * arms.side, arms.high, arms.near);
    put(arm, stock.pill(0.1, 0.28, 'var(--m-body)'), 0, -0.16);
    return arm;
  }) as [Object3D, Object3D];
  const feet = [-1, 1].map((side) => {
    const foot = put(root, stock.ball(0.15, DARK), side * 0.22, 0.05, 0.12);
    foot.scale.set(1, 0.6, 1.3);
    return foot;
  });
  if (isLead && headphones) {
    const { high, wide, flat } = headphones;
    put(body, stock.hoop(wide, 0.05, DARK, 'smooth', Math.PI), 0, high).scale.y = flat;
    for (const side of [-1, 1]) put(body, stock.rod(0.19, 0.15, DARK, 'smooth'), side * (wide + 0.01), high - 0.02).rotation.z = Math.PI / 2;
  }
  const paper = put(body, new Object3D(), 0, hands.high, hands.near);
  put(paper, stock.bar(0.56, 0.4, 0.05, 'var(--m-desk)'));
  put(paper, stock.bar(0.4, 0.07, 0.06, tint), 0, 0.06, 0.01);
  paper.visible = false;

  const bend = { nod: 0, tilt: 0 };
  const hold = (l: number, r: number, y = 0, sway = 0) => {
    left.rotation.set(l, 0, -0.13);
    right.rotation.set(r, 0, 0.13);
    body.position.y = y;
    body.rotation.set(bend.nod, 0, bend.tilt + sway);
  };
  const step = (swing: number) =>
    feet.forEach((foot, at) => {
      const side = at ? Math.PI : 0;
      foot.position.z = 0.12 + Math.sin(swing + side) * 0.26;
      foot.position.y = 0.05 + Math.max(0, Math.cos(swing + side)) * 0.14;
    });
  const rest = () => feet.forEach((foot) => foot.position.set(foot.position.x, 0.05, 0.12));

  return {
    root,
    face: ({ brows: up, frown, eyes: open, gaze: [x, y], mouth: smile, nod, tilt }) => {
      look.position.set(x * 0.05, eyes.high + y * 0.05, eyes.near);
      // A shut eye is still a line.
      for (const lid of lids) lid.scale.set(1, 1.4 * Math.max(0.12, open), 0.45);
      brows.forEach((brow, at) => {
        const side = at ? 1 : -1;
        brow.visible = up !== 0 || frown > 0;
        brow.position.set(side * (eyes.apart - frown * eyes.size * 0.7), eyes.size * (2.4 + up - frown * 0.6), 0.01);
        brow.rotation.z = side * frown * 0.5;
      });
      lips.forEach((lip, at) => {
        const { high, near, wide } = mouth!;
        const half = (PARTS - 1) / 2;
        const across = (at - half) / half;
        const depth = wide * 0.55 * smile;
        lip.position.set(across * wide, high + depth * (across * across - 0.5), near);
        lip.rotation.z = Math.atan((2 * depth * across) / wide);
        lip.scale.set((wide / half) * 1.25, wide * 0.32, 0.03);
      });
      Object.assign(bend, { nod, tilt });
    },
    carry: (isPaper) => {
      paper.visible = isPaper;
    },
    sit: () => {
      rest();
      hold(-0.14, -0.14);
    },
    type: (time) => {
      rest();
      const [l, r, y] = time === null ? [0, 0, 0] : [Math.sin(time * 9) * 0.16, Math.sin(time * 9 + 0.6) * 0.16, Math.sin(time * 2.2) * 0.018];
      hold(-1.05 + l, -1.05 - r, y);
    },
    walk: (time) => {
      const swing = (time ?? 0) * 15;
      step(swing);
      hold(paper.visible ? -1.25 : Math.sin(swing) * 0.6, paper.visible ? -1.25 : -Math.sin(swing) * 0.6, Math.abs(Math.sin(swing)) * 0.12, Math.sin(swing) * 0.06);
    },
    stand: (time) => {
      rest();
      hold(paper.visible ? -1.25 : -0.2, paper.visible ? -1.25 : -0.2, time === null ? 0 : Math.abs(Math.sin(time * 5)) * 0.03);
    },
    wave: (time) => {
      rest();
      hold(-0.3, -2.75 + (time === null ? 0 : Math.sin(time * 4.2) * 0.22));
    },
    hold: () => {
      rest();
      hold(-1.25, -1.25);
    },
    // Its shapes belong to the stock, which others use as well.
    dispose: () => root.removeFromParent(),
  };
}
