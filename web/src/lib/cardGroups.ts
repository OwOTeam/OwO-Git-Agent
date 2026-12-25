import type { Card, CardWorker } from '../api/types';

/** What the cards of a column can be put together by. */
export const GROUPINGS = ['none', 'agent', 'model', 'talk'] as const;
export type Grouping = (typeof GROUPINGS)[number];

/** Nobody works on it, or the conversation does not say with which model. */
export const NOBODY = '';
export const NO_MODEL = '?';

/**
 * The conversations that work on a card, the latest first. Something that was
 * only mentioned in one belongs to whoever it was given to.
 */
export function workersOf(card: Card): CardWorker[] {
  const claimed = card.workers.filter((worker) => worker.claimed);
  return card.origin === 'talk' || !claimed.length ? card.workers : claimed;
}

/** Cards with the same key stand together. */
export function groupKey(card: Card, by: Grouping): string {
  const worker = workersOf(card)[0];
  if (!worker || by === 'none') return NOBODY;
  if (by === 'agent') return worker.agent;
  if (by === 'model') return worker.model ?? NO_MODEL;
  return `${worker.agent} ${worker.talk ?? worker.task ?? worker.title}`;
}

export interface CardGroup {
  key: string;
  cards: Card[];
}

/** The groups in the order of their first cards. What nobody works on comes last. */
export function groupsOf(cards: Card[], by: Grouping): CardGroup[] {
  const groups = new Map<string, Card[]>();
  for (const card of cards) {
    const key = groupKey(card, by);
    groups.set(key, [...(groups.get(key) ?? []), card]);
  }
  const all = [...groups].map(([key, list]) => ({ key, cards: list }));
  return [...all.filter(({ key }) => key !== NOBODY), ...all.filter(({ key }) => key === NOBODY)];
}

/** The same cards, with each group in one piece. */
export const inGroups = (cards: Card[], by: Grouping): Card[] =>
  by === 'none' ? cards : groupsOf(cards, by).flatMap((group) => group.cards);
