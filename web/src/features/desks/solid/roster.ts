import type { Object3D } from 'three';
import { isMoving } from '../../../lib/appearance';
import { comingsOf, OPENS, WALK_IN, type Times } from '../../../lib/floor/comings';
import { smooth } from '../../../lib/floor/moves';
import type { Chair, Office } from '../../../lib/floor/office';
import type { Cast, Person } from './cast';
import type { Stock } from './stock';
import { makeWorker, type Sitting, type Worker } from './worker';

export const clock = () => performance.now() / 1000;
/** Whoever gives up a seat is on the way out before the next one comes in. */
const HANDOVER = 0.5;

export interface Seated extends Sitting {
  /** `null` for a single desk. */
  area: string | null;
  began: number | null;
}

/** Somebody at a moment: when it came or left, and how much of its desk is there. */
export interface Present {
  one: Seated;
  worker: Worker;
  times: Times;
  /** From 0 to 1. */
  grown: number;
}

/** Everybody with a chair of the office. */
function seatsOf({ areas, single }: Cast, office: Office): Seated[] {
  const sit = (person: Person, chair: Chair | undefined | null, area: string | null, isLead: boolean, number: number): Seated[] =>
    chair ? [{ ...person, name: person.program, isLead, number, chair, area }] : [];
  return [
    ...areas.flatMap(({ id, lead, seats }, at) => [
      ...sit(lead, office.areas[at]?.lead, id, true, 0),
      ...seats.flatMap((one, number) => sit(one, office.areas[at]?.seats[number], id, false, number)),
    ]),
    ...single.flatMap((one, number) => sit(one, office.open?.seats[number], null, false, number)),
  ];
}

/** Who is in the office, who has just come and who is leaving. */
export function makeRoster(stock: Stock, world: Object3D) {
  let people: Seated[] = [];
  let cast: Cast | null = null;
  const workers = new Map<string, { worker: Worker; key: string; last: Seated }>();
  /** When somebody was first seen, or got up, while the page was open. */
  const joined = new Map<string, number>();
  const leaving = new Map<string, number>();

  /** The same conversation can go on under a new number. It stays where it is. */
  function rename(id: string): boolean {
    const heir = people.find(({ before }) => before.includes(id));
    if (!heir || workers.has(heir.id)) return false;
    workers.set(heir.id, workers.get(id)!);
    joined.set(heir.id, joined.get(id) ?? -Infinity);
    workers.delete(id);
    return true;
  }

  return {
    get people() {
      return people;
    },
    find: (id: string) => people.find((one) => one.id === id),
    placeOf: ({ id, chair }: Seated) => workers.get(id)?.worker.place ?? chair,
    /** Where somebody is who is not on the chair. */
    walkerOf: ({ id }: Seated) => workers.get(id)?.worker.walker ?? null,

    seat: (next: Cast, office: Office) => {
      cast = next;
      people = seatsOf(next, office);
      const isNew = workers.size === 0;
      // Whoever was there when the page was opened sits there already, and the past has its own times.
      const isWatched = !isNew && isMoving() && next.replay === null;
      let hasLeft = false;
      for (const id of [...workers.keys()]) {
        if (leaving.has(id) || people.some((one) => one.id === id) || rename(id)) continue;
        leaving.set(id, isWatched ? clock() : -Infinity);
        hasLeft = true;
      }
      for (const one of people) {
        leaving.delete(one.id);
        if (!joined.has(one.id)) joined.set(one.id, isWatched ? clock() + (hasLeft ? HANDOVER : 0) : -Infinity);
        const key = [one.tint, one.agent, one.isLead, one.number % 3, one.nick.text].join();
        const known = workers.get(one.id);
        if (known?.key === key) known.last = one;
        else {
          known?.worker.remove();
          workers.set(one.id, { worker: makeWorker(stock, world, one), key, last: one });
        }
      }
      for (const id of joined.keys()) if (!workers.has(id)) joined.delete(id);
    },

    /** Everybody at this moment, on the clock that belongs to it, and how much of each area is there. */
    present: (): { all: Present[]; grown: (area: string) => number; hasChanged: boolean } => {
      const replay = cast?.replay ?? null;
      const now = replay ? replay.at / replay.pace : clock();
      const came = ({ id, began }: Seated) => {
        if (!isMoving()) return -Infinity;
        if (!replay) return joined.get(id) ?? -Infinity;
        return began === null || began <= replay.from ? -Infinity : began / replay.pace;
      };
      const { starts, opens } = comingsOf(people.map((one) => ({ id: one.id, area: one.area, came: came(one) })));
      const grownOf = (area: string) => smooth((now - (opens.get(area) ?? -Infinity)) / OPENS);
      let hasChanged = false;
      const all: Present[] = [];
      for (const [id, { worker, last: one }] of workers) {
        const gone = leaving.get(id);
        if (gone !== undefined) {
          const left = clock() - gone;
          if (left <= WALK_IN) {
            // Somebody else may sit down there. If not, the desk goes, too.
            const isTaken = people.some(({ chair }) => chair.key === one.chair.key);
            all.push({ one, worker, times: { since: Infinity, left }, grown: isTaken ? 0 : smooth(1 - left / OPENS) });
            continue;
          }
          worker.remove();
          workers.delete(id);
          leaving.delete(id);
          hasChanged = true;
          continue;
        }
        const since = now - (starts.get(id) ?? -Infinity);
        // A desk is there a moment before somebody comes to it. In the past, those of an area come together.
        const own = smooth(since / OPENS + 1);
        const grown = one.area === null ? own : replay ? grownOf(one.area) : Math.min(own, grownOf(one.area));
        all.push({ one, worker, times: { since, left: null }, grown });
      }
      return { all, grown: grownOf, hasChanged };
    },
  };
}

export type Roster = ReturnType<typeof makeRoster>;
