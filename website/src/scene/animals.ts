import * as T from 'three';
import { moves } from './bake';
import { INK, add, ball, box, clamp, curve, inLogoColours, rod } from './clay';

export interface Animal {
  g: T.Group; head: T.Group; arms: T.Mesh[]; eyes: T.Mesh[]; tail?: T.Mesh;
  /** When it last jumped. */
  hop: number;
  /** When it began to eat. */
  chews: number; seed: number; base: number;
}

function eyes(head: T.Object3D, y: number, z: number, gap: number, size: number, c = INK) {
  return [-1, 1].map((s) => {
    const e = add(head, ball, c, [s * gap, y, z], [size, size * 1.25, size * 0.5]);
    moves(e); e.castShadow = false;
    const g = add(e, ball, '#ffffff', [0.3, 0.4, 0.8], 0.3); g.castShadow = false;
    return e;
  });
}
function body(c: string, belly?: string): Animal {
  const g = moves(new T.Group()), head = moves(new T.Group());
  add(g, new T.CapsuleGeometry(0.4, 0.42, 8, 24), c, [0, 0.62, 0]);
  if (belly) add(g, ball, belly, [0, 0.6, 0.16], [0.3, 0.42, 0.3]);
  head.position.y = 1.36;
  g.add(head);
  const arms = [-1, 1].map((s) => add(g, new T.CapsuleGeometry(0.1, 0.34, 6, 14), c, [s * 0.36, 0.78, 0.3], 1, [-1.15, 0, s * -0.25]));
  return { g, head, arms, eyes: [], hop: -9, chews: -9, seed: 0, base: 0 };
}
export const kinds = {
  dog(): Animal {
    const a = body('#5b3a2b', '#fff4e6'), h = a.head;
    add(h, ball, '#5b3a2b', [0, 0, 0], [0.5, 0.46, 0.45]);
    add(h, ball, '#fff4e6', [0, -0.02, 0.2], [0.17, 0.44, 0.3]);
    add(h, ball, '#fff4e6', [0, -0.14, 0.38], [0.24, 0.18, 0.2]);
    add(h, ball, INK, [0, -0.06, 0.57], [0.08, 0.06, 0.05]);
    for (const s of [-1, 1]) add(h, ball, '#3c241a', [s * 0.45, 0.1, -0.02], [0.13, 0.32, 0.18], [0, 0, s * 0.35]);
    a.eyes = eyes(h, 0.08, 0.41, 0.2, 0.065);
    add(a.g, new T.TorusGeometry(0.3, 0.05, 10, 28), '#f4623a', [0, 1.0, 0.02], 1, [1.5, 0, 0]);
    return a;
  },
  octopus(): Animal {
    const a = body('#8f7be0'), h = a.head;
    a.g.children[0].scale.set(0.8, 0.7, 0.8);
    add(h, ball, '#8f7be0', [0, 0.12, 0], [0.56, 0.6, 0.54]);
    for (const [x, y, r] of [[-0.25, 0.55, 0.08], [0.1, 0.62, 0.06], [0.32, 0.44, 0.07]]) add(h, ball, '#b9a9f5', [x, y, 0.26], [r, r, r * 0.6]);
    a.eyes = eyes(h, 0.02, 0.5, 0.2, 0.075);
    a.arms.forEach((m) => m.removeFromParent());
    a.arms = [-1.25, -0.8, -0.35, 0.35, 0.8, 1.25].map((x, i) => {
      const arm = curve([[0, 0, 0], [x * 0.5, -0.05, 0.25], [x * 0.95, 0.14, 0.45], [x, 0.02, 0.75]]);
      return add(a.g, new T.TubeGeometry(arm, 18, 0.095, 10), i % 2 ? '#8f7be0' : '#a290ea', [0, 0.84, 0]);
    });
    return a;
  },
  cat(): Animal {
    const a = body('#8d97a5', '#f5f3ef'), h = a.head;
    add(h, ball, '#8d97a5', [0, 0, 0], [0.52, 0.45, 0.45]);
    for (const s of [-1, 1]) {
      add(h, new T.ConeGeometry(0.19, 0.36, 18), '#8d97a5', [s * 0.3, 0.42, 0], 1, [0, 0, s * -0.3]);
      add(h, new T.ConeGeometry(0.1, 0.22, 14), '#f3b7b0', [s * 0.3, 0.4, 0.1], 1, [0.1, 0, s * -0.3]);
    }
    add(h, ball, '#f5f3ef', [0, -0.14, 0.33], [0.22, 0.15, 0.17]);
    add(h, ball, '#e88a80', [0, -0.07, 0.5], [0.05, 0.035, 0.03]);
    a.eyes = eyes(h, 0.05, 0.42, 0.21, 0.07);
    const tail = curve([[0, 0.3, -0.3], [0.5, 0.25, -0.5], [0.75, 0.75, -0.45], [0.6, 1.1, -0.45]]);
    a.tail = add(a.g, new T.TubeGeometry(tail, 24, 0.09, 10), '#8d97a5');
    return a;
  },
  owl: () => inLogoColours((): Animal => {
    const a = body('#f0562f', '#ffe9e0'), h = a.head;
    add(h, ball, '#f4623a', [0, 0, 0], [0.55, 0.47, 0.47]);
    for (const s of [-1, 1]) {
      add(h, new T.ConeGeometry(0.15, 0.34, 16), '#f0562f', [s * 0.36, 0.42, 0], 1, [0, 0, s * -0.55]);
      add(h, ball, '#ffffff', [s * 0.21, 0.04, 0.36], [0.205, 0.215, 0.12]);
      add(h, new T.TorusGeometry(0.215, 0.024, 10, 36), INK, [s * 0.215, 0.04, 0.47]);
    }
    add(h, rod(0.02, 0.06), INK, [0, 0.07, 0.49], 1, [0, 0, 1.57]);
    add(h, new T.ConeGeometry(0.08, 0.17, 12), '#ffc83d', [0, -0.12, 0.47], 1, [2.7, 0, 0]);
    a.eyes = eyes(h, 0.03, 0.47, 0.19, 0.095);
    a.arms.forEach((m) => { m.removeFromParent(); });
    a.arms = [-1, 1].map((s) => add(a.g, new T.CapsuleGeometry(0.1, 0.34, 6, 14), '#b8391b', [s * 0.36, 0.78, 0.3], [1.3, 1.1, 0.8], [-1.15, 0, s * -0.25]));
    return a;
  }),
  squirrel(): Animal {
    const a = body('#c9713a', '#ffeedd'), h = a.head;
    add(h, ball, '#c9713a', [0, 0, 0], [0.46, 0.42, 0.42]);
    for (const s of [-1, 1]) {
      add(h, new T.ConeGeometry(0.11, 0.34, 14), '#a95627', [s * 0.27, 0.42, 0], 1, [0, 0, s * -0.2]);
      add(h, ball, '#ffeedd', [s * 0.15, -0.12, 0.28], [0.19, 0.16, 0.16]);
    }
    add(h, ball, INK, [0, -0.04, 0.44], [0.055, 0.04, 0.04]);
    a.eyes = eyes(h, 0.08, 0.38, 0.19, 0.065);
    const tail = curve([[0, 0.25, -0.35], [0.45, 0.35, -0.75], [0.6, 1.1, -0.8], [0.62, 1.7, -0.6], [0.85, 1.75, -0.4]]);
    for (let i = 0; i <= 12; i++) { const p = tail.getPoint(i / 12); add(a.g, ball, i > 9 ? '#ffd9b3' : '#b9622f', [p.x, p.y, p.z], 0.17 + Math.sin(i / 12 * 3) * 0.16); }
    return a;
  },
  hamster(): Animal {
    const a = body('#eebc72', '#fffaf0'), h = a.head;
    h.position.y = 1.16;
    add(h, ball, '#eebc72', [0, 0, 0], [0.5, 0.42, 0.42]);
    for (const s of [-1, 1]) {
      add(h, ball, '#d99b4a', [s * 0.33, 0.33, 0], [0.13, 0.13, 0.07]);
      add(h, ball, '#fffaf0', [s * 0.22, -0.1, 0.25], [0.22, 0.2, 0.18]);
    }
    add(h, ball, '#d9756a', [0, -0.02, 0.43], [0.045, 0.035, 0.03]);
    a.eyes = eyes(h, 0.08, 0.39, 0.18, 0.065);
    return a;
  },
  robot(): Animal {
    const a = body('#f4f6f8', '#dfe6ec'), h = a.head;
    add(h, box(0.86, 0.68, 0.7, 0.26), '#f4f6f8');
    add(h, box(0.66, 0.4, 0.1, 0.14), '#26303b', [0, 0, 0.33]);
    a.eyes = eyes(h, 0.02, 0.38, 0.15, 0.055, '#8fe3ff');
    add(h, rod(0.02, 0.2), '#9aa6b2', [0, 0.42, 0]); add(h, ball, '#a3e635', [0, 0.54, 0], 0.07, [0, 0, 0], 0.5);
    return a;
  },
};


/** Breathes, blinks, looks at the pointer and jumps when it was poked. */
export function live(a: Animal, t: number, clock: number, mouse: T.Vector2, turned = 0) {
  const blink = (t * 0.9 + a.seed) % 4.2 < 0.12 ? 0.12 : 1;
  for (const e of a.eyes) e.scale.y = e.scale.x * 1.25 * blink;
  a.head.rotation.y += (clamp(mouse.x * 0.45, -0.5, 0.5) - turned - a.head.rotation.y) * 0.08;
  a.head.rotation.x += (-mouse.y * 0.14 + 0.05 - a.head.rotation.x) * 0.08;
  a.g.rotation.z = 0;
  a.head.rotation.z = Math.sin(t * 0.8 + a.seed) * 0.04;
  const since = clock - a.hop, chew = clock - a.chews;
  if (chew > 0 && chew < 1.7) a.head.rotation.x += Math.sin(chew * 22) * 0.035;
  a.g.position.y = a.base + (since > 0 && since < 0.7 ? Math.abs(Math.sin(since / 0.7 * 6.28)) * 0.28 : 0) + Math.sin(t * 2 + a.seed) * 0.012;
}
