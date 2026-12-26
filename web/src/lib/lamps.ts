import type { Light, ProjectLamp } from '../api/follow';

/** Seconds. Between two turns an agent is quiet for a moment, and its lamp must not flicker. */
export const LINGER = 15;
/** Seconds without an answer of the service. After that nobody can say who works. */
export const LOST = 30;

/** What is more urgent comes first. */
const LIGHTS: Light[] = ['waits', 'works', 'limit'];

export interface Lit extends ProjectLamp {
  /** When it goes out, because nobody works any more. Seconds since 1970. */
  until: number | null;
}

/** Only what somebody wants to hear: neither the steps nor who else has joined. */
export interface LampNews {
  project: string;
  what: 'starts' | 'asks' | 'ends';
}

const isSame = (one: Lit, other: Lit) => JSON.stringify(one) === JSON.stringify(other);

/**
 * The lamps after a new answer. One that worked goes out a little later;
 * whoever waited for the user or for the quota has nothing left to say. `heard`
 * is the time of the answer before. What did not change stays the same object,
 * so that nothing is drawn again because of it.
 */
export function litNow(before: Lit[], fresh: ProjectLamp[], heard: number, now: number): Lit[] {
  const resting = before
    .filter((lamp) => lamp.light === 'works' && !fresh.some(({ project }) => project === lamp.project))
    .map((lamp) => ({ ...lamp, until: lamp.until ?? heard + LINGER }))
    .filter(({ until }) => until > now);
  return [...fresh.map((lamp): Lit => ({ ...lamp, until: null })), ...resting].map(
    (lamp) => before.find((old) => old.project === lamp.project && isSame(old, lamp)) ?? lamp,
  );
}

/** Whoever has used up the quota is not at work. */
const atWork = (lamps: Lit[]) => new Map(lamps.filter(({ light }) => light !== 'limit').map(({ project, light }) => [project, light]));

export function newsOf(before: Lit[], after: Lit[]): LampNews[] {
  const [old, next] = [atWork(before), atWork(after)];
  const begun = [...next].flatMap(([project, light]): LampNews[] => {
    if (light === 'waits' && old.get(project) !== 'waits') return [{ project, what: 'asks' }];
    return old.has(project) ? [] : [{ project, what: 'starts' }];
  });
  const ended = [...old.keys()].filter((project) => !next.has(project));
  return [...begun, ...ended.map((project): LampNews => ({ project, what: 'ends' }))];
}

/** One sign for several projects: the most urgent light, and how many of them have it. */
export function signOf(lamps: Lit[]): { light: Light; count: number } | null {
  const light = LIGHTS.find((one) => lamps.some((lamp) => lamp.light === one));
  return light ? { light, count: lamps.filter((lamp) => lamp.light === light).length } : null;
}

export const byUrgency = (lamps: Lit[]) => LIGHTS.flatMap((light) => lamps.filter((lamp) => lamp.light === light));

/**
 * The lamps of all projects. It lives outside of React: with 200 projects in
 * the list, only the one lamp that has changed is drawn again.
 */
export class LampStore {
  private lit: Lit[] = [];
  private heard: number | null = null;
  private readonly listeners = new Set<() => void>();

  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => void this.listeners.delete(listener);
  };
  readonly all = () => this.lit;
  readonly of = (project: string) => this.lit.find((lamp) => lamp.project === project);

  /** Returns the news. After a while without answers there are none: it only says how things are. */
  hear(fresh: ProjectLamp[], now: number): LampNews[] {
    const before = this.lit;
    const heard = this.heard ?? now;
    const isNew = this.heard === null || now - heard > LOST;
    this.heard = now;
    this.show(litNow(before, fresh, heard, now));
    return isNew ? [] : newsOf(before, this.lit);
  }

  /** The service did not answer. For a moment that says nothing. */
  miss(now: number) {
    if (this.heard !== null && now - this.heard >= LOST) this.show([]);
  }

  private show(next: Lit[]) {
    if (next.length === this.lit.length && next.every((lamp, at) => lamp === this.lit[at])) return;
    this.lit = next;
    for (const listener of this.listeners) listener();
  }
}
