import type * as T from 'three';
import { moves } from './bake';
import { clamp } from './clay';

export type ToyName = 'cabinet' | 'rack' | 'projector' | 'board' | 'laptop' | 'mug' | 'wheel' | 'books' | `snack.${'dog' | 'octopus' | 'cat' | 'owl' | 'squirrel' | 'hamster' | 'robot'}`;
export interface Toy {
  name: ToyName; root: T.Object3D;
  /** How high above the thing its words appear. */
  height: number;
  since: number;
  /** Called for every picture. `age` is the time since the click, and very large before the first one. */
  play(age: number, t: number): void;
  start?(clock: number): void;
}

/** Up and down again within `long` seconds, once. */
export const bump = (age: number, long: number) => Math.sin(clamp(age / long) * Math.PI);

/** Everything in the office that answers when somebody clicks it. */
export class Toys {
  readonly all: Toy[] = [];

  add(name: ToyName, root: T.Object3D, height: number, play: Toy['play'], start?: Toy['start']) {
    moves(root).userData.hit = name;
    this.all.push({ name, root, height, play, start, since: -1e6 });
  }

  move(clock: number, t: number) { for (const toy of this.all) toy.play(clock - toy.since, t); }

  /** Gives the thing that was clicked. There may be several of a name, so `root` decides. */
  touch(root: T.Object3D, clock: number) {
    const toy = this.all.find((one) => one.root === root);
    // It finishes what it does before it begins again.
    if (toy && clock - toy.since > 1.2) { toy.since = clock; toy.start?.(clock); }
    return toy;
  }
}
