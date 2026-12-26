import { CatmullRomCurve3, LatheGeometry, Vector2, Vector3 } from 'three';
import { put } from '../stock';
import { makeFigure, type Build } from './figure';

/** The outline from below to above. */
const EGG = [[0, 0], [0.36, 0.01], [0.52, 0.14], [0.58, 0.5], [0.565, 0.95], [0.5, 1.36], [0.36, 1.66], [0.18, 1.79], [0, 1.82]] as const;

const egg = () => {
  const line = new CatmullRomCurve3(EGG.map(([x, y]) => new Vector3(x, y, 0))).getPoints(24);
  return new LatheGeometry(line.map(({ x, y }) => new Vector2(Math.max(0, x), y)), 28);
};

/** For a program that this one does not know yet. */
export const round: Build = (palette) =>
  makeFigure(
    palette,
    {
      arms: { side: 0.56, high: 0.78, near: 0.1 },
      eyes: { high: 1.28, near: 0.555, apart: 0.15, size: 0.052, colour: 'var(--m-eye)', shines: true },
      hands: { high: 0.72, near: 0.74 },
      headphones: { high: 1.28, wide: 0.56, flat: 1.05 },
    },
    (body) => {
      const { stock, tint } = palette;
      put(body, stock.form('egg', egg, 'var(--m-body)', 'smooth', true));
      put(body, stock.ball(1, 'var(--m-visor)'), 0, 1.27, 0.2).scale.set(0.435, 0.255, 0.37);
      put(body, stock.hoop(0.545, 0.085, tint), 0, 0.93).rotation.x = Math.PI / 2;
    },
  );
