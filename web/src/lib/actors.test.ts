import { expect, test } from 'vitest';
import type { Card, WorkActor } from '../api/types';
import { byAgent, cardsOf, childrenOf, featuresOf } from './actors';

const totals = { files: [], commits: [], steps: null, spent: null, cost: null, unpriced: 0 };
const actor = (id: string, part: Partial<WorkActor> = {}): WorkActor => ({
  agent: 'claude',
  id,
  title: id,
  model: null,
  folder: '/shop',
  branch: null,
  parent: null,
  presence: 'quiet',
  began_at: '2026-12-25T10:00:00Z',
  active_at: '2026-12-25T10:00:00Z',
  going: false,
  doing: null,
  end: null,
  beside: { running: 0, done: 0, failed: 0, stopped: 0, unclear: 0 },
  totals,
  ...part,
});

test('each agent has its own list, with those at work first and helpers below their conversation', () => {
  const actors = [
    actor('a'),
    actor('b', { going: true }),
    actor('b:1', { parent: { actor: 'b', how: 'helper' } }),
    actor('c', { parent: { actor: 'b', how: 'instructions' } }),
    actor('x', { agent: 'codex' }),
  ];
  const groups = byAgent(actors).map(({ agent, talks }) => [agent, ...talks.map(({ id }) => id)]);
  expect(groups).toEqual([
    ['claude', 'b', 'a', 'c'],
    ['codex', 'x'],
  ]);
  expect(childrenOf(actors, actors[1]!).map(({ id }) => id)).toEqual(['b:1', 'c']);
  expect(byAgent([])).toEqual([]);
});

test('the features of a conversation are the labels of its cards', () => {
  const card = (labels: string[], talk: string) => ({ labels, workers: [{ agent: 'claude', talk }] }) as unknown as Card;
  const cards = [card(['!api', 'docs'], 'a'), card(['API'], 'a'), card(['web'], 'b')];
  expect(cardsOf(cards, actor('a'))).toHaveLength(2);
  expect(cardsOf(cards, actor('a', { agent: 'codex' }))).toEqual([]);
  expect(featuresOf(cardsOf(cards, actor('a'))).map((name) => name.toLowerCase())).toEqual(['api', 'docs']);
});
