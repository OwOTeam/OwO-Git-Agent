import { expect, test } from 'vitest';
import type { Card, WorkActor } from '../src/api/types';
import { branchesOf, byAgent, cardsOf, childrenOf, featuresOf, helpersOf, isHelper, runningBehind, treeOf, type Branch, type Tree } from '../src/lib/actors';

const totals = { files: [], commits: [], steps: null, spent: null, cost: null, unpriced: 0 };
const actor = (id: string, part: Partial<WorkActor> = {}): WorkActor => ({
  agent: 'claude',
  id,
  before: [],
  title: id,
  model: null,
  folder: '/shop',
  branch: null,
  parent: null,
  presence: 'quiet',
  hook: null,
  outcome: null,
  began_at: '2026-12-25T10:00:00Z',
  active_at: '2026-12-25T10:00:00Z',
  going: false,
  doing: null,
  end: null,
  beside: { running: 0, done: 0, failed: 0, stopped: 0, unclear: 0 },
  totals,
  archived: false,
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

test('helpers stand below the one that sent them out', () => {
  const helper = (id: string, parent: string) => actor(id, { parent: { actor: parent, how: 'helper' } });
  const actors = [actor('b'), helper('b:1', 'b'), helper('b:2', 'b:1'), actor('c', { parent: { actor: 'b', how: 'instructions' } }), helper('c:3', 'c')];
  const names = (branches: Branch[]): unknown[] => branches.map(({ actor: { id }, helpers }) => [id, ...names(helpers)]);
  // The helpers of another conversation are shown there.
  expect(names(branchesOf(actors, actors[0]!))).toEqual([['b:1', ['b:2']], ['c']]);
  expect(helpersOf(actors, actors[0]!).map(({ id }) => id)).toEqual(['b:1', 'b:2']);
  // A record that makes no sense does not go round in circles.
  const round = [helper('b:1', 'b:2'), helper('b:2', 'b:1')];
  expect(names(branchesOf(round, { agent: 'claude', id: 'b:1' }))).toEqual([['b:2', ['b:1']]]);
});

test('the map puts everybody below whoever it comes from, and loses nobody', () => {
  const below = (id: string, parent: string, how: 'helper' | 'instructions' | 'copy' = 'instructions') => actor(id, { parent: { actor: parent, how } });
  const names = (trees: Tree[]): unknown[] => trees.map(({ actor: { id }, helpers, talks }) => [id, names(helpers), names(talks)]);
  const actors = [actor('a'), below('b', 'a'), below('a:1', 'a', 'helper'), below('a:2', 'a:1', 'helper'), below('c', 'b', 'copy'), below('d', 'gone'), actor('x', { agent: 'codex' })];
  expect(names(treeOf(actors, 'claude'))).toEqual([
    ['a', [['a:1', [['a:2', [], []]], []]], [['b', [], [['c', [], []]]]]],
    ['d', [], []],
  ]);
  expect(names(treeOf(actors, 'codex'))).toEqual([['x', [], []]]);
  expect(names(treeOf([below('a', 'b'), below('b', 'a')], 'claude'))).toEqual([['a', [], [['b', [], []]]]]);
});

test('a card adds up what runs behind it', () => {
  const beside = (running: number) => ({ running, done: 5, failed: 0, stopped: 0, unclear: 0 });
  const card = { workers: [{ agent: 'claude', talk: 'a' }, { agent: 'claude', talk: 'b' }, { agent: 'codex', talk: null }] } as unknown as Card;
  const actors = [actor('a', { beside: beside(2) }), actor('b', { beside: beside(1) }), actor('c', { beside: beside(9) }), actor('a', { agent: 'codex', beside: beside(9) })];
  expect(runningBehind(actors, card)).toBe(3);
  expect(runningBehind([], card)).toBe(0);
  // The card still names the record in which the conversation began.
  expect(runningBehind([actor('new', { before: ['a'], beside: beside(4) })], card)).toBe(4);
  expect(helpersOf([actor('a:1', { parent: { actor: 'new', how: 'helper' } })], actor('new', { before: ['a'] }))).toHaveLength(1);
});

test('the features of a conversation are the labels of its cards', () => {
  const card = (labels: string[], talk: string) => ({ labels, workers: [{ agent: 'claude', talk }] }) as unknown as Card;
  const cards = [card(['!api', 'docs'], 'a'), card(['API'], 'a'), card(['web'], 'b')];
  expect(cardsOf(cards, actor('a'))).toHaveLength(2);
  expect(cardsOf(cards, actor('a', { agent: 'codex' }))).toEqual([]);
  expect(featuresOf(cardsOf(cards, actor('a'))).map((name) => name.toLowerCase())).toEqual(['api', 'docs']);
});

test('a Codex thread is a helper only when its parent is the one that sent it as a helper', () => {
  const codex = (id: string, parent: WorkActor['parent'] = null) => actor(id, { agent: 'codex', parent });
  const lead = codex('lead');
  const child = codex('child', { actor: 'lead', how: 'helper' });
  const nested = codex('nested', { actor: 'child', how: 'helper' });
  const copy = codex('copy', { actor: 'lead', how: 'copy' });
  const instructions = codex('other', { actor: 'lead', how: 'instructions' });
  const punctuated = codex('stand:alone');
  const actors = [lead, child, nested, copy, instructions, punctuated];
  expect(byAgent(actors)[0]?.talks).toEqual([lead, copy, instructions, punctuated]);
  expect(helpersOf(actors, lead)).toEqual([child, nested]);
  expect(branchesOf(actors, lead)[0]).toEqual({ actor: child, helpers: [{ actor: nested, helpers: [] }] });
  expect(isHelper(punctuated)).toBe(false);
});
