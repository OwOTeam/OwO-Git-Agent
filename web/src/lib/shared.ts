import type { Card, WorkActor, WorkBond } from '../api/types';
import { isHelper } from './actors';
import { keyOf } from './bonds';

/** A task, a branch or a file that connects conversations. */
export interface Shared {
  kind: 'card' | 'branch' | 'file';
  /** Of a card its id, otherwise the name. */
  id: string;
  /** The keys of its conversations. */
  talks: string[];
  /** Those of them that get in each other's way there. */
  clashing: string[];
}

export const KINDS = ['card', 'branch', 'file'] as const;

/**
 * What the conversations have in common, and the tasks that were given to them.
 * Within a kind, each stands near its conversations, so that few lines cross.
 */
export function sharedOf(bonds: WorkBond[], cards: Card[], actors: WorkActor[]): Shared[] {
  const found = new Map<string, Shared>();
  const add = (kind: Shared['kind'], id: string, talks: string[], isClash = false) => {
    const name = `${kind} ${id}`;
    const known = found.get(name) ?? { kind, id, talks: [], clashing: [] };
    known.talks = [...new Set([...known.talks, ...talks])];
    if (isClash) known.clashing = [...new Set([...known.clashing, ...talks])];
    found.set(name, known);
  };
  const order = new Map(actors.filter((actor) => !isHelper(actor)).map((actor, at) => [keyOf(actor), at]));
  // A card can name an older record of a conversation.
  const names = new Map(actors.flatMap((actor) => [actor.id, ...actor.before].map((id) => [keyOf({ agent: actor.agent, id }), keyOf(actor)])));
  for (const card of cards) {
    const workers = card.workers.flatMap(({ agent, talk }) => (talk ? [names.get(keyOf({ agent, id: talk })) ?? ''] : []));
    const talks = [...new Set(workers)].filter((key) => order.has(key));
    const isGiven = card.origin !== 'talk' && card.workers.some(({ claimed }) => claimed);
    if (talks.length > 1 || (talks.length === 1 && isGiven)) add('card', card.id, talks);
  }
  for (const { between, clash, files, apart, branch } of bonds) {
    const ends = between.map(keyOf);
    files.forEach((file) => add('file', file, ends, clash));
    apart.forEach((file) => add('file', file, ends));
    // With a file in common, that is what they clash on.
    if (branch) add('branch', branch, ends, clash && !files.length);
  }
  const height = ({ talks }: Shared) => talks.reduce((sum, key) => sum + (order.get(key) ?? 0), 0) / talks.length;
  return [...found.values()].sort(
    (one, other) => KINDS.indexOf(one.kind) - KINDS.indexOf(other.kind) || height(one) - height(other) || one.id.localeCompare(other.id),
  );
}
