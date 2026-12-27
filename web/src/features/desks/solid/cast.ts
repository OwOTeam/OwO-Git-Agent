import type { DeskEvent } from '../../../api/desks';
import type { DeskLook } from '../../../lib/desks';
import type { Nickname } from '../../../lib/nicknames';
import type { GaveUp } from '../../../lib/solid';
import type { Line } from './traffic';

/** Somebody with a seat, as the page knows it. */
export interface Person {
  id: string;
  /** The records that this conversation went on from. */
  before: string[];
  agent: string;
  /** The name of the program, for the front of the desk. */
  program: string;
  /** The name on the desk. */
  nick: Nickname;
  tint: string;
  look: DeskLook;
  /** When it was heard of first, in seconds since 1970. */
  began: number | null;
}

/** Everything that is shown at a moment. The scene is worked out from it alone. */
export interface Cast {
  areas: { id: string; lead: Person; seats: Person[]; merged: string[] }[];
  /** Teams that rest in a room. */
  closed: string[];
  single: Person[];
  line: Line[];
  /** Who works for whom that leads. */
  chiefs: Map<string, string>;
  events: DeskEvent[];
  /** Came in just now. */
  arrivals: DeskEvent[];
  /** A moment of the past, and how many of its seconds go by within one. `null` for now. */
  replay: { at: number; from: number; pace: number; isPlaying: boolean } | null;
  /** The user has given this program a star, and it hangs at the wall. Now, whatever moment is shown. */
  hasStar: boolean;
}

export interface Wishes {
  /** Somebody was clicked, or nobody. */
  onOpen: (id: string | null) => void;
  /** A room was clicked. */
  onWake: (id: string) => void;
  /** Which area is looked at. `null` for all. */
  onArea: (id: string | null) => void;
  onGiveUp: (why: GaveUp) => void;
}
