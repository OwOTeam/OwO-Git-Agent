import { CylinderGeometry } from 'three';
import { put } from '../stock';
import { makeFigure, type Build } from './figure';

const WHITE = 'var(--m-body)';

/** "May I?": its head is a speech bubble, because it says first what it is about to do. Drawn for this program, and no logo. */
export const bubble: Build = (palette) =>
  makeFigure(
    palette,
    {
      arms: { side: 0.56, high: 0.78, near: 0.1 },
      eyes: { high: 1.6, near: 0.36, apart: 0.24, size: 0.078, colour: 'var(--m-pupil)' },
      mouth: { high: 1.36, near: 0.375, wide: 0.11 },
      hands: { high: 0.72, near: 0.74 },
      headphones: { high: 1.52, wide: 0.8, flat: 0.78 },
    },
    (body) => {
      const { stock, tint } = palette;
      put(body, stock.block(0.84, 0.95, 0.7, 0.3, WHITE, 'smooth', true), 0, 0.5);
      put(body, stock.block(1.56, 1.02, 0.74, 0.34, WHITE, 'smooth', true), 0, 1.53);
      const tail = put(body, stock.form('tail', () => new CylinderGeometry(0, 0.27, 0.78, 20), WHITE, 'smooth'), -0.6, 1.02, 0.16);
      tail.rotation.z = Math.PI - 0.62;
      tail.scale.z = 0.7;
      put(body, stock.block(0.9, 0.19, 0.78, 0.09, tint), 0, 0.86);
    },
  );
