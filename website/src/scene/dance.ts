import { clamp } from './clay';
import type { Name, Worker } from './office';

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

/** How everybody gets out from behind the desk without walking through it, or through somebody's snacks. */
const ROUTES: Partial<Record<Name, [number, number][]>> = {
  dog: [[-1.65, -2.9], [-1.7, -1.2]],
  octopus: [[-2.85, -1.75], [-2.35, -0.2]],
  squirrel: [[3.4, -1.6], [2.95, -0.1]],
  hamster: [[2.95, -3.3], [2.6, -1.1]],
};
/** Units for each second. Nobody ever moves faster, so nobody can jump from place to place. */
const WALK = 2.7, SKIP = 3.3;

interface Dancer { x: number; z: number; turn: number; rest: number; next: number; pace: number; isDancing: boolean }
const towards = (from: number, to: number, part: number) => from + Math.atan2(Math.sin(to - from), Math.cos(to - from)) * part;

/** When there are fireworks, nobody stays at the desk. They walk to the middle, dance, and walk back. */
export class Dance {
  private began = -1; private ends = -1; private first = 0;
  private readonly dancers = new Map<Worker, Dancer>();

  start(clock: number, seconds: number) {
    // Whoever is still on the way back simply turns round.
    for (const me of this.dancers.values()) me.isDancing = false;
    this.began = clock; this.ends = clock + seconds; this.first = Math.floor(Math.random() * STYLES.length);
  }
  stop(clock: number) { this.ends = Math.min(this.ends, clock); }

  move(crew: Worker[], clock: number, dt: number) {
    if (this.began < 0 || clock < this.began) return;
    const isOn = clock < this.ends, s = clock - this.began, style = STYLES[(this.first + Math.floor(s / 4.6)) % STYLES.length];
    crew.forEach((a, i) => {
      const { spot, g } = a, seat = spot.position, r = spot.rotation.y, route = ROUTES[a.name] ?? [];
      let me = this.dancers.get(a);
      if (!me) {
        // They leave one after the other.
        if (!isOn || s < i * 0.16) return;
        me = { x: seat.x, z: seat.z, turn: r + g.rotation.y, rest: g.rotation.y, next: 0, pace: 0, isDancing: false }; this.dancers.set(a, me);
      }
      if (!isOn) me.isDancing = false;
      const step = style(i, crew.length, s);
      // `next` counts the corners of the route that lie behind: up on the way out, down on the way home.
      const goal: [number, number] = isOn ? route[me.next] ?? [step.x, step.z] : route[me.next - 1] ?? [seat.x, seat.z];
      const dx = goal[0] - me.x, dz = goal[1] - me.z, far = Math.hypot(dx, dz), isCorner = isOn ? me.next < route.length : me.next > 0;
      // Slowly off, and slowly to a stop.
      me.pace = Math.min(me.pace + dt * 7, isCorner ? WALK : Math.min(me.isDancing ? SKIP : WALK, 0.5 + far * 5));
      const go = Math.min(far, me.pace * dt);
      if (far > 1e-4) { me.x += dx / far * go; me.z += dz / far * go; }
      if (isCorner && far < 0.16) me.next += isOn ? 1 : -1;
      if (isOn && !isCorner && far < 0.35) me.isDancing = true;
      // The robot has no seat. It is always on its way, so it can only come close.
      const near = a.name === 'robot' ? 0.06 : 0.02, isHome = !isOn && !isCorner && far < near, turn = me.isDancing ? step.turn : isHome ? r + me.rest : Math.atan2(dx, dz);
      me.turn = towards(me.turn, turn, 1 - Math.exp(-dt * 9));

      const x = me.x - seat.x, z = me.z - seat.z, foot = clock * 11 + i;
      g.position.x = x * Math.cos(r) - z * Math.sin(r); g.position.z = x * Math.sin(r) + z * Math.cos(r);
      g.rotation.y = me.turn - r; a.isAway = !isHome;
      const swing = clamp(me.pace / WALK);
      g.position.y += me.isDancing ? step.up : isHome ? 0 : Math.abs(Math.sin(foot)) * 0.11 * swing;
      g.rotation.z += me.isDancing ? step.lean : isHome ? 0 : Math.sin(foot) * 0.07 * swing;
      if (!isHome) a.arms.forEach((arm, k) => { arm.rotation.x = me.isDancing ? -2.5 + Math.sin(s * 9 + k * 2 + i) * 0.45 : a.arms.length > 2 ? Math.sin(foot + k) * 0.12 : -0.5 + Math.sin(foot + k * Math.PI) * 0.6; });
      if (me.isDancing) a.head.rotation.x -= 0.16;
      if (isHome && Math.abs(Math.sin((me.turn - r - me.rest) / 2)) < near) { g.position.x = g.position.z = 0; g.rotation.y = me.rest; this.dancers.delete(a); }
    });
    if (!isOn && !this.dancers.size) this.began = -1;
  }
}
