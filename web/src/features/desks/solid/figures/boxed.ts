import { put } from '../stock';
import { makeFigure, type Build } from './figure';

const BOARD = 'var(--m-lid)';

/** "The sandbox": it works inside a box, and asks before it leaves it. The tape has the colour of its seat. No logo either. */
export const boxed: Build = (palette) =>
  makeFigure(
    palette,
    {
      arms: { side: 0.43, high: 1.1, near: 0.56 },
      eyes: { high: 1.42, near: 0.47, apart: 0.19, size: 0.075, colour: 'var(--m-pupil)' },
      hands: { high: 1, near: 0.95 },
      headphones: { high: 1.36, wide: 0.58, flat: 1.02 },
    },
    (body) => {
      const { stock, tint } = palette;
      put(body, stock.ball(0.56, 'var(--m-body)', 'smooth', true), 0, 1.24).scale.set(1, 1.08, 0.92);
      for (const side of [-1, 1]) {
        put(body, stock.block(1.4, 0.98, 0.09, 0.035, BOARD, 'smooth', true), 0, 0.54, side * 0.5);
        put(body, stock.block(0.09, 0.98, 1, 0.035, BOARD, 'smooth', true), side * 0.66, 0.54);
        put(body, stock.block(0.5, 0.06, 1, 0.025, BOARD, 'smooth'), side * 0.87, 0.94).rotation.z = -side * 0.6;
      }
      put(body, stock.bar(1.3, 0.08, 1, BOARD), 0, 0.12);
      put(body, stock.block(1.44, 0.2, 1.13, 0.03, tint), 0, 0.46);
    },
  );
