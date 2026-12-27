import { Object3D } from 'three';
import type { DeskLook, ItemLook, ItemState, SeatState } from '../../../lib/desks';
import { cellsOf } from '../../../lib/floor/moves';
import type { Nickname } from '../../../lib/nicknames';
import { lay, put, type Piece, type Stock } from './stock';

/** Colours of the pictures: the same meaning as everywhere, and orange only for what the user has to do. */
const INKS: Record<SeatState, string> = {
  working: 'var(--p-ink)',
  in_line: 'var(--p-ink)',
  your_turn: 'var(--p-alarm-strong)',
  done: 'var(--p-good-ink)',
  halted: 'var(--p-muted)',
  failed: 'var(--p-danger)',
  unclear: 'var(--p-muted)',
  absent: 'var(--p-muted)',
};
const ITEM_INKS: Record<ItemState, string> = {
  running: 'var(--p-accent-ink)',
  waiting: 'var(--p-ink)',
  done: INKS.done,
  failed: INKS.failed,
  stopped: INKS.halted,
  unclear: INKS.unclear,
};
const DESK = 'var(--m-desk)';
const SIDE = 'var(--m-side)';
const LID = 'var(--m-lid)';
const DARK = 'var(--p-ink)';

/** So many things fit on the desk. The others are counted in the card. */
const TILES = 3;

/** Three dots that can hop, the sign for whoever is at work. */
function threeDots(stock: Stock, size: number, colour: string) {
  const dots = new Object3D();
  for (const at of [-1, 0, 1]) put(dots, stock.disc(size, colour), at * size * 3);
  return dots;
}

const hop = (dots: Object3D, time: number | null, high: number) =>
  dots.children.forEach((dot, at) => {
    dot.position.y = time === null ? 0 : Math.max(0, Math.sin(time * 5 - at * 0.75)) * high;
  });

/** Pictures of states, of which one is shown at a time. */
function signs<State extends string>(stock: Stock, into: Object3D, inks: Record<State, string>, size: number, dotted: NoInfer<State>, z: number) {
  const made = new Map<State, Object3D>();
  const dots = put(into, threeDots(stock, size * 0.12, inks[dotted]), 0, 0, z);
  return {
    dots,
    show: (state: State | null) => {
      dots.visible = state === dotted;
      if (state && state !== dotted && !made.has(state)) made.set(state, put(into, stock.sign(state, inks[state], size), 0, 0, z));
      for (const [one, sign] of made) sign.visible = one === state;
    },
  };
}

/** What is still open comes first, then what failed, then the latest. */
function chosen(items: ItemLook[]): ItemLook[] {
  const rank = ({ state }: ItemLook) => (state === 'running' || state === 'waiting' ? 0 : state === 'failed' ? 1 : 2);
  return items.toSorted((a, b) => rank(a) - rank(b) || b.item.from - a.item.from).slice(0, TILES).sort((a, b) => a.item.from - b.item.from);
}

export interface DeskPlace {
  root: Object3D;
  /** What is on it follows from how it looks at a moment. `light` is the lamp and the screen, from 0 to 1. */
  show: (look: DeskLook, light: number) => void;
  /** The small movements that go on and on. */
  move: (time: number | null, state: SeatState) => void;
}

interface Wish {
  tint: string;
  name: string;
  nick: Nickname;
  isLead: boolean;
  /** The number of its seat, for the small things on it. */
  number: number;
}

/**
 * A desk with its chair, a laptop, a lamp, the plate with the name of whoever
 * sits there, and the front with the name of the program and the steps.
 */
export function makeDesk(stock: Stock, { tint, name, nick, isLead, number }: Wish): DeskPlace {
  const root = new Object3D();
  const wide = isLead ? 3.9 : 3.1;
  put(root, stock.rod(0.44, isLead ? 0.3 : 0.46, SIDE, 'matte', true, 0.5), 0, isLead ? 0.15 : 0.23, -0.95);
  if (!isLead) put(root, stock.rod(2.12, 0.05, 'var(--m-mat)', 'matte', false, 2.16), 0, 0.025, -0.3);
  lay(put(root, stock.blur('shadow', wide + 1.1, 2.3, 'var(--m-shade)'), 0, 0.07, 0.3));
  const pool = lay(put(root, stock.blur('light', 1, 1, 'var(--m-lamp)'), 0, 0.06, -0.2));
  const ring = lay(put(root, stock.halo(2.2, 'var(--p-alarm-strong)'), 0, 0.055, -0.3));

  put(root, stock.block(wide, 0.13, 1.3, 0.06, DESK, 'smooth', true), 0, 0.98, 0.25);
  for (const side of [-1, 1]) put(root, stock.block(0.12, 0.92, 1.1, 0.05, SIDE, 'matte', true), side * (wide / 2 - 0.16), 0.46, 0.25);
  put(root, stock.block(wide - 0.38, 0.74, 0.07, 0.03, DESK, 'smooth'), 0, 0.55, 0.8);
  put(root, stock.bar(wide - 0.38, 0.07, 0.075, tint), 0, 0.89, 0.802);
  put(root, stock.words(name, DARK, 1.8), 0, 0.58, 0.842);
  // It leans back, as one sees it from above, and begins a little below the edge, or it would hide the screen.
  const plate = put(root, new Object3D(), 0, 1.146, 0.87);
  plate.rotation.x = -0.35;
  put(plate, stock.block(2.62, 0.46, 0.05, 0.02, 'var(--m-plate)', 'matte', true));
  put(plate, stock.words(nick.text, 'var(--m-plate-ink)', 2.5, nick.dir), 0, 0, 0.028);
  const cells: Piece[] = [];

  const laptop = put(root, new Object3D(), isLead ? 0 : -0.28, 1.05, 0.3);
  put(laptop, stock.block(1, 0.05, 0.6, 0.02, LID, 'smooth'), 0, 0.02, -0.2);
  const lid = put(laptop, new Object3D(), 0, 0.04, 0.12);
  lid.rotation.x = 0.16;
  put(lid, stock.block(1.02, 0.6, 0.05, 0.06, LID, 'smooth', true), 0, 0.3);
  const face = put(lid, new Object3D(), 0, 0.31, 0);
  const sign = signs(stock, face, INKS, 0.46, 'working', 0.032);

  const tiles = Array.from({ length: TILES }, (_, at) => {
    const tile = put(root, new Object3D(), (isLead ? 0.8 : 0.62) + at * 0.42, 1.36, 0.48);
    tile.rotation.x = -0.2;
    // Above the plate with the name, or it would hide them.
    put(tile, stock.bar(0.08, 0.16, 0.05, SIDE), 0, -0.26);
    put(tile, stock.block(0.38, 0.38, 0.1, 0.08, DESK, 'smooth'));
    return { tile, sign: signs(stock, tile, ITEM_INKS, 0.28, 'running', 0.056) };
  });

  // On only while something is wanted from the user, as at a machine in a factory.
  const lamp = put(root, new Object3D(), -(wide / 2 - 0.22), 1.04, 0.05);
  put(lamp, stock.rod(0.03, 0.62, LID, 'smooth'), 0, 0.31);
  const bulb = put(lamp, stock.pill(0.115, 0.14, SIDE, 'matte'), 0, 0.74);
  const lit = put(lamp, stock.pill(0.115, 0.14, 'var(--p-alarm-strong)', 'plain'), 0, 0.74);

  if (!isLead) trinket(stock, root, tint, number % 3);

  let shown: SeatState = 'absent';
  return {
    root,
    show: ({ state, spell, items, need }, light) => {
      shown = state;
      const isOn = light > 0.02;
      const isBright = state === 'working' || state === 'in_line' || state === 'your_turn' || state === 'failed';
      const wideness = (isLead ? 5.6 : 4.1) * (isBright ? light : 0);
      pool.visible = wideness > 0.05;
      pool.scale.set(wideness, wideness, 1);
      ring.visible = lit.visible = need !== null && isOn;
      bulb.visible = !lit.visible;
      sign.show(isOn && state !== 'absent' ? state : null);
      face.scale.setScalar(Math.max(0.001, light));

      const { lit: done, all } = isOn ? cellsOf(spell?.steps) : { lit: 0, all: 0 };
      while (cells.length < all) cells.push(put(root, stock.bar(0.2, 0.08, 0.04, DARK, 'plain'), 0, 0.3, 0.84));
      cells.forEach((cell, at) => {
        cell.visible = at < all;
        cell.position.x = (at - (all - 1) / 2) * 0.27;
        cell.tone = stock.tone(at < done ? DARK : 'var(--p-control)');
        cell.scale.y = at < done ? 0.1 : 0.05;
      });

      const some = isOn ? chosen(items) : [];
      tiles.forEach((one, at) => {
        one.tile.visible = at < some.length;
        one.sign.show(some[at]?.state ?? null);
        one.tile.scale.setScalar(Math.max(0.001, light));
      });
    },
    move: (time) => {
      if (shown === 'working') hop(sign.dots, time, 0.09);
      // Whoever waits turns the glass now and then.
      if (shown === 'in_line') face.rotation.z = time === null ? 0 : Math.PI * turned(((time % 3.2) - 2.3) / 0.8);
      else face.rotation.z = 0;
      for (const { sign: one } of tiles) if (one.dots.visible) hop(one.dots, time, 0.05);
    },
  };
}

const turned = (part: number) => {
  const way = Math.min(1, Math.max(0, part));
  return way * way * (3 - 2 * way);
};

/** Something small, so that not all desks are the same. It means nothing. */
function trinket(stock: Stock, root: Object3D, tint: string, kind: number) {
  if (kind === 0) put(root, stock.rod(0.12, 0.22, tint), 1.25, 1.155, -0.12);
  else if (kind === 1) {
    const cup = put(root, stock.rod(0.12, 0.26, LID, 'smooth'), 1.2, 1.17, -0.1);
    for (const [x, lean] of [[-0.05, 0.12], [0.05, -0.1], [0, 0.02]] as const) put(cup, stock.bar(0.035, 0.42, 0.035, x ? DARK : tint), x, 0.2).rotation.z = lean;
  } else {
    for (const at of [0, 1, 2]) put(root, stock.bar(0.62, 0.09, 0.44, at === 1 ? tint : SIDE), 1.05, 1.09 + at * 0.095, -0.1).rotation.y = at * 0.16;
  }
}
