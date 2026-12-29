import { clamp, ease } from './clay';
import type { Worker } from './office';

interface Step { x: number; z: number; turn: number; up: number; lean: number }
const TAU = Math.PI * 2, MIDDLE = 0.75;

/** What everybody does with the music. `i` of `n` is the place in the group, `s` the seconds since it began. */
const STYLES: ((i: number, n: number, s: number) => Step)[] = [
  // Round and round, holding on to nobody.
  (i, n, s) => { const a = i / n * TAU + s * 0.85; return { x: Math.cos(a) * 2.05, z: MIDDLE + Math.sin(a) * 1.75, turn: -a, up: Math.abs(Math.sin(s * 6.2 + i)) * 0.3, lean: Math.sin(s * 6.2 + i) * 0.12 }; },
  // In a row, looking up at the sky, and one after the other jumps for joy.
  (i, n, s) => ({ x: (i - (n - 1) / 2) * 0.86, z: MIDDLE + (i % 2 ? 0.75 : -0.35), turn: Math.PI + Math.sin(s * 3 + i) * 0.22, up: Math.max(0, Math.sin(s * 5.4 - i * 0.75)) * 0.62, lean: Math.sin(s * 2.7 + i) * 0.1 }),
  // Everybody for themselves.
  (i, n, s) => { const a = i / n * TAU + 0.4, spin = i % 3 === 0 ? s * 5 : Math.sin(s * 3.1 + i * 2) * 0.9; return { x: Math.cos(a) * 1.95, z: MIDDLE + Math.sin(a) * 1.65, turn: spin, up: Math.abs(Math.sin(s * (5.5 + i % 2) + i * 1.3)) * 0.4, lean: Math.sin(s * 5.5 + i) * 0.24 }; },
  // Towards each other and back, facing the visitor.
  (i, n, s) => { const a = i / n * TAU, r = 1.75 + Math.sin(s * 2.6) * 0.45; return { x: Math.cos(a) * r, z: MIDDLE + Math.sin(a) * r * 0.85, turn: Math.sin(s * 5.2) * 0.35, up: Math.abs(Math.sin(s * 5.2)) * 0.34, lean: Math.sin(s * 5.2 + i * Math.PI) * 0.18 }; },
];

/** When there are fireworks, nobody stays at the desk. */
export class Dance {
  private began = -1; private ends = -1; private first = 0;
  private readonly now = new Map<Worker, Step & { part: number; rest: number }>();

  start(clock: number, seconds: number) { this.began = clock; this.ends = clock + seconds; this.first = Math.floor(Math.random() * STYLES.length); }
  stop(clock: number) { this.ends = Math.min(this.ends, clock); }

  move(crew: Worker[], clock: number, dt: number) {
    if (this.began < 0) return;
    const isOn = clock < this.ends, s = clock - this.began, style = STYLES[(this.first + Math.floor(s / 3.8)) % STYLES.length];
    let isBack = true;
    crew.forEach((a, i) => {
      const { spot, g } = a, seat = spot.position, r = spot.rotation.y, aim = style(i, crew.length, s);
      let me = this.now.get(a);
      if (!me) { me = { ...aim, part: 0, rest: g.rotation.y }; this.now.set(a, me); }
      // They leave one after the other, and jump over their desks.
      me.part = clamp(me.part + (isOn && s > i * 0.13 ? dt : isOn ? 0 : -dt) / 0.95);
      const near = 1 - Math.exp(-dt * 7), part = ease(me.part);
      me.x += (aim.x - me.x) * near; me.z += (aim.z - me.z) * near; me.up = aim.up; me.lean = aim.lean;
      me.turn += Math.atan2(Math.sin(aim.turn - me.turn), Math.cos(aim.turn - me.turn)) * near;
      if (me.part > 0) isBack = false;
      const dx = (me.x - seat.x) * part, dz = (me.z - seat.z) * part, turn = me.turn - r;
      g.position.x = dx * Math.cos(r) - dz * Math.sin(r); g.position.z = dx * Math.sin(r) + dz * Math.cos(r);
      g.position.y += Math.sin(me.part * Math.PI) * 1.7 + me.up * part;
      g.rotation.y = me.rest + Math.atan2(Math.sin(turn - me.rest), Math.cos(turn - me.rest)) * part; g.rotation.z += me.lean * part;
      a.arms.forEach((arm, k) => { arm.rotation.x += (-2.5 + Math.sin(s * 9 + k * 2 + i) * 0.45 - arm.rotation.x) * part * (a.arms.length > 2 ? 0.16 : 1); });
      a.head.rotation.x -= 0.16 * part;
    });
    if (isBack && !isOn) { for (const [a, me] of this.now) { a.g.position.x = a.g.position.z = 0; a.g.rotation.y = me.rest; a.g.rotation.z = 0; } this.now.clear(); this.began = -1; }
  }
}
