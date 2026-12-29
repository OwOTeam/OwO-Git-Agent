import * as T from 'three';
import type { Animal } from './animals';
import { moves } from './bake';
import { add, ball, box, rod } from './clay';
import { bump, type Toys } from './toys';

type Heap = (to: T.Object3D) => void;
/** Where things lie on a little heap. */
const HEAP: [number, number, number][] = [[-0.2, 0, 0.08], [0.02, 0, 0.12], [0.22, 0, 0.06], [-0.1, 0, -0.1], [0.13, 0, -0.1], [-0.07, 0.13, 0.03], [0.12, 0.13, 0.02]];
const heap = (make: (to: T.Object3D, i: number) => void, size = 1): Heap => (to) => HEAP.forEach(([x, y, z], i) => {
  const one = new T.Group(); one.position.set(x, y + 0.08, z); one.rotation.y = i * 1.9; one.scale.setScalar(size); to.add(one); make(one, i);
});

/** Everybody likes something else. */
const SNACKS = {
  /** Biscuits like bones. */
  dog: heap((to) => { add(to, new T.CapsuleGeometry(0.042, 0.17, 4, 10), '#bone', [0, 0, 0], 1, [0, 0, 1.57]); for (const x of [-1, 1]) for (const z of [-1, 1]) add(to, ball, '#bone', [x * 0.11, 0, z * 0.04], 0.055); }),
  /** Shrimps and a crab. */
  octopus: heap((to, i) => {
    if (i !== 6) { add(to, new T.TorusGeometry(0.085, 0.036, 8, 18, 3.9), '#shrimp', [0, 0.03, 0], 1, [0.5, 0, i]); add(to, new T.ConeGeometry(0.05, 0.08, 6), '#crab', [0.09, 0.03, 0.02]); return; }
    add(to, ball, '#crab', [0, 0.1, 0], [0.17, 0.08, 0.13]);
    for (const s of [-1, 1]) { add(to, ball, '#crab', [s * 0.21, 0.16, 0.07], [0.07, 0.06, 0.05]); for (let k = 0; k < 3; k++) add(to, rod(0.014, 0.16), '#crab', [s * 0.19, 0.05, -0.06 + k * 0.06], 1, [0, 0, s * 1.1]); add(to, ball, '#2a0c0a', [s * 0.05, 0.2, 0.08], 0.022); }
  }),
  /** Dried fish, one across the other. */
  cat: (to) => {
    for (let i = 0; i < 5; i++) {
      const fish = new T.Group(); fish.position.set((i % 2 - 0.5) * 0.12, 0.08 + i * 0.062, (i % 3 - 1) * 0.08); fish.rotation.y = i * 0.75 - 0.9; fish.scale.setScalar(1.25); to.add(fish);
      add(fish, ball, '#fish', [0, 0, 0], [0.19, 0.04, 0.075]); add(fish, new T.ConeGeometry(0.085, 0.13, 3), '#fish', [0.21, 0, 0], [1, 1, 0.35], [Math.PI / 2, 0, Math.PI / 2]); add(fish, ball, '#2a0c0a', [-0.13, 0.026, 0.03], 0.016); add(fish, box(0.012, 0.012, 0.1, 0.004), '#drawer', [-0.07, 0.036, 0]);
    }
  },
  /** Dried berries. */
  owl: heap((to, i) => { for (const [x, y, z] of [[0, 0, 0], [0.09, 0.01, 0.04], [0.02, 0.06, -0.05]]) add(to, ball, i % 2 ? '#berry' : '#plum', [x, y, z], 0.062); }),
  /** Acorns and nuts. */
  squirrel: heap((to, i) => {
    if (i % 3 === 2) { add(to, ball, '#nut', [0, 0.02, 0], [0.1, 0.085, 0.085]); add(to, new T.TorusGeometry(0.086, 0.01, 6, 24), '#shell', [0, 0.02, 0]); return; }
    add(to, ball, '#nut', [0, 0, 0], [0.075, 0.1, 0.075]); add(to, ball, '#shell', [0, 0.06, 0], [0.088, 0.055, 0.088]); add(to, rod(0.012, 0.05), '#shell', [0, 0.13, 0]);
  }),
  /** Sunflower seeds. */
  hamster: (to) => { for (let i = 0; i < 26; i++) { const a = i * 2.4, r = 0.055 * Math.sqrt(i); add(to, ball, i % 3 ? '#seed' : '#bone', [Math.cos(a) * r, 0.05 + (0.3 - r) * 0.55, Math.sin(a) * r * 0.75], [0.036, 0.022, 0.07], [0.3 * Math.sin(a), a, 0]); } },
  /** Batteries. */
  robot: (to) => { for (let i = 0; i < 6; i++) { const x = (i % 3 - 1) * 0.2, z = i < 3 ? 0.09 : -0.12; add(to, rod(0.075, 0.26), i % 2 ? '#a9d4f5' : '#rack', [x, 0.14, z]); add(to, rod(0.076, 0.07), '#steel', [x, 0.24, z]); add(to, rod(0.03, 0.05), '#steel', [x, 0.3, z]); } },
} satisfies Record<string, Heap>;

/** A low cabinet with what `who` likes: a heap on top, and more of it behind the open front. */
export function snackBar(to: T.Object3D, who: keyof typeof SNACKS, x: number, z: number, turn: number, toys: Toys, eater: Animal) {
  const g = new T.Group(); g.position.set(x, 0, z); g.rotation.y = turn; to.add(g);
  for (const s of [-1, 1]) add(g, box(0.06, 0.62, 0.6, 0.02), '#fffaf3', [s * 0.4, 0.37, 0]);
  add(g, box(0.86, 0.06, 0.6, 0.02), '#fffaf3', [0, 0.1, 0]); add(g, box(0.92, 0.07, 0.66, 0.03), '#fffaf3', [0, 0.7, 0]); add(g, box(0.8, 0.6, 0.04, 0.01), '#ead8c2', [0, 0.38, -0.27]);
  add(g, box(0.94, 0.035, 0.03, 0.01), '#a9d4f5', [0, 0.7, 0.33]);
  add(g, rod(0.3, 0.05, 0.37), '#steel', [0, 0.76, 0]);
  const top = moves(new T.Group()), store = new T.Group(); top.position.y = 0.77; store.position.y = 0.13; store.scale.setScalar(0.95); g.add(top, store);
  SNACKS[who](top); SNACKS[who](store);
  // The snack jumps, and whoever it belongs to is delighted and chews.
  toys.add(`snack.${who}`, g, 1.5, (age) => { top.position.y = 0.77 + bump(age, 0.7) * 0.5; top.rotation.y = bump(age, 1.1) * 2.4; }, (clock) => { eater.hop = clock + 0.25; eater.chews = clock + 0.9; });
}
