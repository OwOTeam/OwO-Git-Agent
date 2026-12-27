import { Object3D } from 'three';
import type { DeskLook, SeatState } from '../../../lib/desks';
import type { Chair } from '../../../lib/floor/office';
import { CHAIR } from '../../../lib/floor/areas';
import { placeOf, SETTLE, WALK_IN, type Roads, type Times, type Whereabouts } from '../../../lib/floor/comings';
import { isBlinking, moodOf } from '../../../lib/floor/mood';
import type { Walk } from '../../../lib/floor/moves';
import { ahead, type Place, type Point } from '../../../lib/floor/ways';
import type { Nickname } from '../../../lib/nicknames';
import { figureFor } from './figures';
import { makeDesk } from './desk';
import { put, type Stock } from './stock';

/** One moment of the scene, for everybody in it. */
export interface Beat {
  /** Time goes by: it is now, or the past is played. */
  isLive: boolean;
  /** Seconds, for the movements that go on and on. `null` if there are none now. */
  time: number | null;
  /** How much of a way that has begun is done with this picture. 1 is all of it. */
  rate: number;
  /** From where one looks at the office. */
  around: number;
  bench: Point;
}

/** How somebody sits: who it is, where, and what it looks like at the moment. */
export interface Sitting {
  id: string;
  /** The records that this conversation went on from. */
  before: string[];
  agent: string;
  name: string;
  nick: Nickname;
  tint: string;
  isLead: boolean;
  number: number;
  chair: Chair;
  look: DeskLook;
}

const turnTo = (from: number, to: number, part: number) => from + Math.atan2(Math.sin(to - from), Math.cos(to - from)) * part;

/** Whom somebody listens to who has come to talk. */
export interface Company {
  walk: Walk;
  /** The one that stands beside it now. */
  guest: Point | null;
  /** It has just handed something out. */
  isGiving: boolean;
}

/** Whoever leads sits on a step, on a chair that is as much lower. */
export const LEAD_STEP = 0.16;

/** Somebody and the desk. Both are there for as long as the conversation has the seat. */
export function makeWorker(stock: Stock, office: Object3D, { agent, name, nick, tint, isLead, number, id }: Sitting) {
  const root = put(office, new Object3D());
  const desk = makeDesk(stock, { tint, name, nick, isLead, number });
  root.add(desk.root);
  const figure = figureFor(agent)({ stock, tint, isLead });
  root.add(figure.root);
  /** Everybody blinks and types a little differently. */
  const own = [...id].reduce((all, letter) => (all * 31 + letter.charCodeAt(0)) % 97, 7) / 10;
  let at: Place | null = null;
  let heading: number | null = null;
  let last = '';
  let walker: Place | null = null;

  /** Where somebody on the chair looks. */
  const gazeOf = (state: SeatState, place: Place, { around, bench }: Beat, { guest }: Company): number => {
    if (guest) return Math.atan2(guest.x - place.x, guest.z - place.z) * 0.6 + place.turn * 0.4;
    if (state === 'in_line') return turnTo(place.turn, Math.atan2(bench.x - place.x, bench.z - place.z), 0.45);
    if (state === 'your_turn') return turnTo(place.turn, around, 0.6);
    return place.turn;
  };

  function act({ deed }: Whereabouts, state: SeatState, time: number | null, { walk, isGiving }: Company) {
    figure.carry(walk.far > 0 && !walk.isBack);
    if (deed === 'walk') figure.walk(time ?? 0);
    else if (deed === 'stand') figure.stand(time);
    else if (isGiving) figure.hold(time);
    else if (state === 'working') figure.type(time);
    else if (state === 'your_turn') figure.wave(time);
    else figure.sit(time);
  }

  return {
    root,
    /** Where its desk is now: it glides if the office is arranged anew. */
    get place() {
      return at;
    },
    /** Where it is itself, unless it sits. */
    get walker() {
      return walker;
    },
    /**
     * Everything about it at one moment. `steps` is a clock that runs also while
     * nothing moves by itself, for whoever walks. Says whether it is under way.
     */
    show: ({ chair, look }: Sitting, times: Times, roads: Roads, company: Company, beat: Beat, steps: number, grown: number): { isBusy: boolean; hasMoved: boolean } => {
      const { rate, time } = beat;
      const goal: Place = { x: chair.x, z: chair.z, turn: chair.turn };
      const far = at ? Math.hypot(goal.x - at.x, goal.z - at.z) : 0;
      at = !at || far < 0.01 || rate === 1 ? goal : { x: at.x + (goal.x - at.x) * rate, z: at.z + (goal.z - at.z) * rate, turn: turnTo(at.turn, goal.turn, rate) };
      desk.root.position.set(at.x, isLead ? LEAD_STEP : 0, at.z);
      desk.root.rotation.y = at.turn;
      desk.root.visible = grown > 0;
      desk.root.scale.setScalar(Math.max(0.001, grown));

      const seat: Place = { ...ahead(at, CHAIR), turn: at.turn };
      const where = placeOf(agent, seat, times, roads, company.walk);
      const { state } = look;
      const isHere = !where.isAway && state !== 'absent';
      desk.show(look, isHere ? where.light : 0);
      desk.move(time, state);

      figure.root.visible = isHere;
      walker = isHere && where.deed !== 'sit' ? where : null;
      const isSeated = where.deed === 'sit';
      const aim = isSeated ? gazeOf(state, seat, beat, company) : where.turn;
      heading = heading === null || rate === 1 ? aim : turnTo(heading, aim, Math.min(1, rate * (isSeated ? 1 : 2)));
      const turning = Math.abs(Math.sin((heading - aim) / 2));
      if (turning < 0.004) heading = aim;
      if (isHere) {
        figure.root.position.set(where.x, where.y, where.z);
        figure.root.rotation.y = heading;
        const mood = moodOf(isSeated ? state : 'done');
        const blinks = time !== null && isBlinking(time, own);
        figure.face(blinks ? { ...mood, eyes: 0 } : mood);
        act(where, state, isSeated ? (time === null ? null : time + own) : steps, company);
      }
      // Shadows are only drawn again if something large has moved.
      const now = [at.x, at.z, isHere, where.x, where.z, where.y, heading, state, grown].map((one) => (typeof one === 'number' ? one.toFixed(2) : one)).join();
      const hasMoved = now !== last;
      last = now;
      const isComing = times.left !== null ? !where.isAway : times.since < WALK_IN + SETTLE;
      return { isBusy: far >= 0.01 || turning >= 0.004 || (beat.isLive && (isComing || company.walk.far > 0)), hasMoved };
    },
    remove: () => {
      figure.dispose();
      root.removeFromParent();
    },
  };
}

export type Worker = ReturnType<typeof makeWorker>;
