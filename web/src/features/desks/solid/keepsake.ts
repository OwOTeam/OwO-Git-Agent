import { ConeGeometry, ExtrudeGeometry, Object3D, Shape, SphereGeometry } from 'three';
import { starCorners } from '../../../lib/starShape';
import { put, type Stock } from './stock';

const FEATHERS = 'var(--p-owl)';
const DARK = 'var(--p-owl-dark)';
const GOLD = 'var(--p-star)';

/** How far the owl reaches above the door. It has to be in the picture. */
export const OWL_HIGH = 1.65;
/** From the middle of the door to that of the star, which takes the wall up to there and as much again. */
export const STAR_ASIDE = 1.53;
const STAR_WIDE = 0.34;

/** One shape for everything round and one for everything pointed, so the graphics card gets only three more. */
const round = (stock: Stock, colour: string, wide: number, high: number, deep: number) => {
  const one = stock.form('owl round', () => new SphereGeometry(1, 20, 14), colour, 'matte', true);
  one.scale.set(wide, high, deep);
  return one;
};
const pointed = (stock: Stock, colour: string, wide: number, high: number, deep = wide) => {
  const one = stock.form('owl pointed', () => new ConeGeometry(1, 1, 18), colour, 'matte', true);
  one.scale.set(wide, high, deep);
  return one;
};

function star(stock: Stock, size: number) {
  const shape = () => {
    const edge = new Shape();
    // In the page `y` goes down, and here it goes up.
    starCorners(0.88).forEach(([x, y], at) => (at ? edge.lineTo(x, -y) : edge.moveTo(x, -y)));
    return new ExtrudeGeometry(edge.closePath(), { depth: 0.16, bevelEnabled: true, bevelThickness: 0.12, bevelSize: 0.12, bevelSegments: 2 }).translate(0, 0, -0.08);
  };
  const one = stock.form('star', shape, GOLD, 'matte', true);
  one.scale.setScalar(size);
  return one;
}

/** The owl of the logo, as an ornament. It looks into the room. */
function owl(stock: Stock) {
  const root = new Object3D();
  put(root, round(stock, FEATHERS, 0.38, 0.43, 0.3), 0, 0.45);
  put(root, round(stock, 'var(--p-owl-belly)', 0.2, 0.2, 0.1), 0, 0.27, 0.235);
  for (const side of [-1, 1]) {
    const ear = put(root, pointed(stock, FEATHERS, 0.11, 0.24, 0.08), side * 0.27, 0.86);
    ear.rotation.z = side * -0.5;
    const wing = put(root, round(stock, 'var(--p-owl-wing)', 0.09, 0.25, 0.2), side * 0.37, 0.42, 0.02);
    wing.rotation.z = side * 0.2;
    put(root, round(stock, 'var(--p-owl-white)', 0.155, 0.155, 0.07), side * 0.165, 0.58, 0.245);
    put(root, round(stock, DARK, 0.08, 0.08, 0.035), side * 0.15, 0.565, 0.3);
    put(root, round(stock, 'var(--p-owl-belly)', 0.08, 0.04, 0.09), side * 0.12, 0.03, 0.22);
  }
  // Flat to the front, and down.
  const beak = put(root, pointed(stock, GOLD, 0.055, 0.12, 0.05), 0, 0.46, 0.31);
  beak.rotation.x = Math.PI;
  // The cap sits a little askew between the ears.
  const cap = put(root, new Object3D(), 0.02, 0.84);
  cap.rotation.z = -0.14;
  put(cap, round(stock, 'var(--p-owl-belly)', 0.19, 0.045, 0.17), 0, 0.01);
  put(cap, pointed(stock, 'var(--p-owl-cap)', 0.17, 0.42), 0, 0.22);
  const top = put(cap, star(stock, 0.14), 0, 0.5);
  top.rotation.z = 0.14;
  return root;
}

/** What stays of a star for this program: one at the wall beside the door, and the owl above it. */
export function hangKeepsake(stock: Stock, into: Object3D, door: { x: number }, wall: { high: number; front: number }) {
  const hung = put(into, star(stock, STAR_WIDE), door.x + STAR_ASIDE, 1.2, wall.front + 0.08);
  hung.rotation.z = 0.16;
  put(into, owl(stock), door.x, wall.high + 0.12, wall.front - 0.08);
}
