import type { Agent, Card, WorkActor } from '../api/types';
import { labelsOf } from './cardLabels';

/** Enough to find a conversation or a helper again. */
export type ActorId = Pick<WorkActor, 'agent' | 'id'>;

export const isSame = (one: ActorId, other: ActorId) => one.agent === other.agent && one.id === other.id;

/** Also by the id of an older record of the same conversation. */
export const goesBy = (actor: WorkActor, id: ActorId) => actor.agent === id.agent && (actor.id === id.id || actor.before.includes(id.id));

/** A helper has no life of its own: it belongs to the conversation that started it. */
export const isHelper = (actor: WorkActor) => actor.parent?.how === 'helper';

/** The cards that come from a conversation or were given to it. */
export const cardsOf = (cards: Card[], actor: WorkActor) => cards.filter((card) => isBehind(actor, card));

const isBehind = (actor: WorkActor, { workers }: Card) => workers.some(({ agent, talk }) => talk !== null && goesBy(actor, { agent, id: talk }));

/** What it is about, taken from the labels of its cards. Each name once. */
export const featuresOf = (cards: Card[]) => [
  ...new Map(cards.flatMap((card) => labelsOf(card).labels).map(({ name }) => [name.toLowerCase(), name])).values(),
];

export interface AgentGroup {
  agent: Agent;
  /** Those that are worked on come first. Otherwise the order stays: the latest first. */
  talks: WorkActor[];
}

/** The conversations of each agent. Helpers are listed with the conversation that started them. */
export function byAgent(actors: WorkActor[]): AgentGroup[] {
  const agents: Agent[] = ['claude', 'codex'];
  return agents.flatMap((agent) => {
    const talks = actors.filter((actor) => actor.agent === agent && !isHelper(actor));
    const sorted = [...talks.filter(({ going }) => going), ...talks.filter(({ going }) => !going)];
    return sorted.length ? [{ agent, talks: sorted }] : [];
  });
}

/** All the helpers of a conversation, also those of its helpers. */
export function helpersOf(actors: WorkActor[], talk: WorkActor): WorkActor[] {
  const found = new Set([talk]);
  for (const chief of found) {
    for (const actor of childrenOf(actors, chief)) {
      if (isHelper(actor)) found.add(actor);
    }
  }
  found.delete(talk);
  return [...found];
}

/**
 * Whom a map shows first, the best one in front: whoever is at work, or else
 * whoever has sent out others. Of several, the one that leads most. Nobody if
 * all of them rest and none leads.
 */
export function toSeeFirst(actors: WorkActor[]): WorkActor[] {
  const talks = actors.filter((actor) => !isHelper(actor));
  const ranks = talks.map((actor) => {
    // Nobody has sent out a copy.
    const sent = childrenOf(talks, actor).filter(({ parent }) => parent?.how === 'instructions').length;
    // The same as its label says. It can be open and have come to rest a minute ago.
    return { actor, works: !actor.outcome, sent, helpers: helpersOf(actors, actor).length };
  });
  return ranks
    .filter(({ works, sent, helpers }) => works || sent + helpers > 0)
    .sort((a, b) => Number(b.works) - Number(a.works) || b.sent - a.sent || b.helpers - a.helpers)
    .map(({ actor }) => actor);
}

export interface Branch {
  actor: WorkActor;
  /** The helpers it sent out itself. */
  helpers: Branch[];
}

/** Whom somebody sent out, and below each helper whom that one sent out. */
export function branchesOf(actors: WorkActor[], id: ActorId, known: string[] = []): Branch[] {
  const children = childrenOf(actors, id).filter((child) => !known.includes(child.id));
  return children.map((actor) => ({
    actor,
    helpers: isHelper(actor) ? branchesOf(actors, actor, [...known, actor.id]) : [],
  }));
}

export interface Tree {
  actor: WorkActor;
  helpers: Tree[];
  /** Conversations of their own that it started, or that began as a copy of it. */
  talks: Tree[];
}

/** Everybody of one agent, each below whoever it comes from. One whose origin is not in the list stands at the top. */
export function treeOf(actors: WorkActor[], agent: Agent): Tree[] {
  const own = actors.filter((actor) => actor.agent === agent);
  const known = new Set<string>();
  const grow = (actor: WorkActor): Tree => {
    known.add(actor.id);
    const children = childrenOf(own, actor).filter(({ id }) => !known.has(id));
    // All of them are known before any of them grows, so that nobody is there twice.
    children.forEach(({ id }) => known.add(id));
    const trees = children.map(grow);
    return {
      actor,
      helpers: trees.filter((tree) => isHelper(tree.actor)),
      talks: trees.filter((tree) => !isHelper(tree.actor)),
    };
  };
  const isTop = ({ parent }: WorkActor) => !own.some(({ id }) => id === parent?.actor);
  const top = own.filter(isTop).map(grow);
  // Records that make no sense can lead round in circles. Nobody is lost by it.
  return [...top, ...own.flatMap((actor) => (known.has(actor.id) ? [] : [grow(actor)]))];
}

/** How much runs in the background of the conversations behind a card. */
export const runningBehind = (actors: WorkActor[], card: Card) =>
  actors
    .filter((actor) => isBehind(actor, card))
    .reduce((sum, actor) => sum + actor.beside.running, 0);

export const childrenOf = (actors: WorkActor[], { agent, id, before = [] }: ActorId & Partial<Pick<WorkActor, 'before'>>) =>
  actors.filter((actor) => actor.agent === agent && actor.parent && (actor.parent.actor === id || before.includes(actor.parent.actor)));
