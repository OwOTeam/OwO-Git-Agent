import type { Agent, Card, WorkActor } from '../api/types';
import { labelsOf } from './cardLabels';

/** Enough to find a conversation or a helper again. */
export type ActorId = Pick<WorkActor, 'agent' | 'id'>;

export const isSame = (one: ActorId, other: ActorId) => one.agent === other.agent && one.id === other.id;

/** A helper has no life of its own: it belongs to the conversation that started it. */
export const isHelper = (actor: WorkActor) => actor.parent?.how === 'helper' && actor.id.includes(':');

/** The cards that come from a conversation or were given to it. */
export const cardsOf = (cards: Card[], { agent, id }: ActorId) =>
  cards.filter((card) => card.workers.some((worker) => worker.agent === agent && worker.talk === id));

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

export const childrenOf = (actors: WorkActor[], { agent, id }: ActorId) =>
  actors.filter((actor) => actor.agent === agent && actor.parent?.actor === id);
