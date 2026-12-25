import type { WorkActor, WorkBond } from '../api/types';
import { isSame, type ActorId } from './actors';

export const keyOf = ({ agent, id }: ActorId) => `${agent} ${id}`;

/** The one at the other end, or nothing if the bond is between others. */
export function otherOf({ between: [one, other] }: WorkBond, id: ActorId): ActorId | null {
  if (isSame(one, id)) return other;
  return isSame(other, id) ? one : null;
}

/** So many lines that were only worked out lead to one conversation. With more, nobody sees anything. */
const MOST = 3;

const isParent = (actors: WorkActor[], child: ActorId, parent: ActorId) => {
  const origin = actors.find((actor) => isSame(actor, child))?.parent;
  return child.agent === parent.agent && origin?.actor === parent.id;
};

/**
 * What is drawn in a map, out of a list with the strongest first. A clash is
 * always drawn. Two that a solid line connects need no second one.
 */
export function drawnOf(bonds: WorkBond[], actors: WorkActor[]): WorkBond[] {
  const lines = new Map<string, number>();
  return bonds.filter(({ between: [one, other], clash }) => {
    if (clash) return true;
    if (isParent(actors, one, other) || isParent(actors, other, one)) return false;
    const ends = [keyOf(one), keyOf(other)];
    if (ends.some((end) => (lines.get(end) ?? 0) >= MOST)) return false;
    ends.forEach((end) => lines.set(end, (lines.get(end) ?? 0) + 1));
    return true;
  });
}
