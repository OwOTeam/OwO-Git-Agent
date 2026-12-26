import { Object3D } from 'three';
import type { ItemState } from '../../../lib/desks';
import { flown, shining, type Move } from '../../../lib/floor/moves';
import { along, type Curve, type Place, type Point } from '../../../lib/floor/ways';
import { put, type Stock } from './stock';

const SIDE = 'var(--m-side)';
const LID = 'var(--m-lid)';
const DESK = 'var(--m-desk)';

/** Dots of light along a line. */
const BEADS = 26;
/** What waits behind the table is counted in the list. */
const WAITING = 3;
/** More than these are only counted. They stand in two piles. */
const BRICKS = 10;
const HIGH = 0.36;

export interface Line {
  /** Whose it is, by the colour. */
  tint: string;
  state: ItemState;
  key: string;
}

/** Everything that moves between the desks, and the table for the tests. */
export function makeTraffic(stock: Stock, scene: Object3D) {
  const root = put(scene, new Object3D());
  const bench = put(root, new Object3D());
  put(bench, stock.block(3.5, 0.36, 0.92, 0.14, SIDE, 'matte', true), 0.1, 0.18);
  put(bench, stock.bar(3.2, 0.05, 0.66, LID, 'smooth'), 0.1, 0.37);
  for (const side of [-1, 1]) put(bench, stock.bar(0.16, 1.06, 0.12, DESK, 'smooth', true), -0.85, 0.72, side * 0.42);
  put(bench, stock.bar(0.2, 0.14, 0.96, DESK, 'smooth', true), -0.85, 1.25);
  const beam = put(bench, stock.bar(0.05, 0.78, 0.7, 'var(--p-accent-ink)', 'plain'), -0.85, 0.8);
  const parcels = new Map<string, { root: Object3D; x: number; size: number }>();

  const flying: Object3D[] = [];
  const beads: Object3D[] = [];
  const piles = new Map<string, Object3D>();

  const letter = (tint: string) => {
    const one = new Object3D();
    put(one, stock.block(1.25, 0.84, 0.1, 0.08, tint));
    put(one, stock.bar(0.86, 0.09, 0.12, DESK), 0, 0.14, 0.01);
    put(one, stock.bar(0.6, 0.09, 0.12, DESK), -0.13, -0.1, 0.01);
    return one;
  };
  const brick = (tint: string) => stock.block(0.72, 0.34, 0.72, 0.08, tint, 'matte', true);

  return {
    stand: ({ x, z, turn }: Place) => {
      bench.position.set(x, 0, z);
      bench.rotation.y = turn;
    },
    /** One runs, and the others wait behind it. Says whether anything is still on its way. */
    queue: (line: Line[], rate: number, time: number | null): boolean => {
      let isBusy = false;
      const shown = line.slice(0, WAITING + 1);
      const isRunning = shown[0]?.state === 'running';
      beam.visible = isRunning;
      beam.position.x = -0.85 + (time === null ? 0 : Math.sin(time * 2.4) * 0.3);
      for (const { key, tint } of shown) {
        if (parcels.has(key)) continue;
        const made = put(bench, new Object3D(), 1.7, 0.62);
        put(made, stock.block(0.5, 0.46, 0.5, 0.08, DESK, 'smooth', true));
        put(made, stock.block(0.52, 0.13, 0.52, 0.04, tint), 0, 0.08);
        parcels.set(key, { root: made, x: 1.7, size: 0 });
      }
      for (const [key, parcel] of parcels) {
        const at = shown.findIndex((one) => one.key === key);
        const goal = at < 0 ? -1.9 : at === 0 && isRunning ? -0.85 : 0.1 + (isRunning ? at - 1 : at) * 0.66;
        const size = at < 0 ? 0 : 1;
        const near = (from: number, to: number) => (rate === 1 || Math.abs(to - from) < 0.01 ? to : from + (to - from) * rate);
        parcel.x = near(parcel.x, goal);
        parcel.size = near(parcel.size, size);
        if (parcel.x !== goal || parcel.size !== size) isBusy = true;
        parcel.root.position.x = parcel.x;
        parcel.root.scale.setScalar(Math.max(0.001, parcel.size));
        if (parcel.size > 0) continue;
        parcel.root.removeFromParent();
        parcels.delete(key);
      }
      return isBusy;
    },
    /** What was merged, piled up beside whoever leads. */
    pile: (id: string, at: Point, tints: string[]) => {
      const key = `${id} ${at.x} ${at.z} ${tints.length} ${tints.at(-1)}`;
      const old = piles.get(id);
      if (old?.name === key) return;
      old?.removeFromParent();
      const made = put(root, new Object3D(), at.x, 0, at.z);
      made.name = key;
      tints.slice(-BRICKS).forEach((tint, one) => {
        const column = Math.floor(one / (BRICKS / 2));
        put(made, brick(tint), column * 0.95, 0.24 + (one % (BRICKS / 2)) * HIGH, column * 0.2).rotation.y = one * 0.22;
      });
      piles.set(id, made);
    },
    dropPiles: (ids: string[]) => {
      for (const [id, pile] of piles) {
        if (ids.includes(id)) continue;
        pile.removeFromParent();
        piles.delete(id);
      }
    },
    /** Letters and bricks in the air, and the light along the lines, for one moment. */
    fly: (moves: { move: Move; tint: string; line: Curve | null; from: Point; to: Point; around: number; above: number }[]) => {
      for (const one of [...flying, ...beads]) one.removeFromParent();
      flying.length = beads.length = 0;
      for (const { move, tint, line, from, to, around, above } of moves) {
        if (line) {
          const [start, end] = shining(move);
          for (let at = 0; at <= BEADS; at++) {
            const way = at / BEADS;
            if (way < start || way > end || end - start < 0.01) continue;
            const { x, z } = along(line, way);
            const bead = put(root, stock.disc(0.1, tint), x, 0.075, z);
            bead.rotation.x = -Math.PI / 2;
            beads.push(bead);
          }
        }
        if (move.kind === 'walk') continue;
        const way = flown(move);
        const isLetter = move.kind === 'letter';
        const body = put(root, isLetter ? letter(tint) : brick(tint));
        body.position.set(from.x + (to.x - from.x) * way, 1.7 + (isLetter ? 0 : -1.2 * way) + Math.sin(way * Math.PI) * 2.7, from.z + (to.z - from.z) * way);
        body.rotation.set(isLetter ? -above : 0, around * 0.6 + (isLetter ? 0 : way * 3), Math.sin(way * Math.PI * 2) * 0.18);
        body.scale.setScalar((0.35 + 0.65 * Math.sin(Math.min(1, way * 1.6) * (Math.PI / 2))) * (way > 0.9 && isLetter ? 1 - (way - 0.9) * 5 : 1));
        flying.push(body);
      }
    },
  };
}

export type Traffic = ReturnType<typeof makeTraffic>;
