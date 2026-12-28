import { expect, test } from 'vitest';
import type { Card, WorkActor } from '../src/api/types';
import { seenOf, wayTo } from '../src/lib/intoView';
import { branchesOf, byAgent, cardsOf, childrenOf, featuresOf, helpersOf, isHelper, runningBehind, toSeeFirst, treeOf, type Branch, type Tree } from '../src/lib/actors';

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

test('a map opens with whoever is at work, or else with whoever leads', () => {
  const rests: Partial<WorkActor> = { outcome: { state: 'done', doing: { kind: 'finished' }, waits: false } };
  const one = (id: string, part: Partial<WorkActor> = {}) => actor(id, { ...rests, ...part });
  const below = (id: string, parent: string, how: 'helper' | 'instructions' | 'copy') => one(id, { parent: { actor: parent, how } });
  const works: Partial<WorkActor> = { outcome: null };
  const first = (actors: WorkActor[]) => toSeeFirst(actors).map(({ id }) => id);
  const team = [below('b', 'lead', 'instructions'), below('c', 'lead', 'instructions'), one('lead'), one('d'), below('d:1', 'd', 'helper'), one('e')];
  // The one that started conversations comes before the one with a helper, and the last one leads nobody.
  expect(first(team)).toEqual(['lead', 'd']);
  // Work counts more, and of two at work the one that leads.
  expect(first([...team, one('f', works)])).toEqual(['f', 'lead', 'd']);
  expect(first([one('f', works), ...team.map((each) => (each.id === 'lead' ? { ...each, ...works } : each))])).toEqual(['lead', 'f', 'd']);
  // Open, but at rest since a minute ago: that is not work.
  expect(first([...team, one('g', { going: true })])).toEqual(['lead', 'd']);
  // Whoever was copied leads nobody, and a helper stands behind its conversation.
  expect(first([one('a'), below('b', 'a', 'copy')])).toEqual([]);
  expect(first([one('a', works), { ...below('a:1', 'a', 'helper'), ...works }])).toEqual(['a']);
  // The same id at another agent is somebody else.
  expect(first([one('a', { agent: 'codex' }), below('b', 'a', 'instructions')])).toEqual([]);
});

test('what can be seen already does not move', () => {
  const area = { left: 100, right: 900, top: 50, bottom: 650 };
  const box = (left: number, top: number) => ({ left, right: left + 240, top, bottom: top + 80 });
  expect(wayTo(area, box(100, 50))).toEqual({ left: 0, top: 0 });
  expect(wayTo(area, box(660, 570))).toEqual({ left: 0, top: 0 });
  // Far below, and further to the right than there is room.
  expect(wayTo(area, box(140, 1000))).toEqual({ left: 0, top: 690 });
  expect(wayTo(area, box(700, 60))).toEqual({ left: 320, top: 0 });
  // Also if only a part of it can be seen, and to the other side.
  expect(wayTo(area, box(0, 20))).toEqual({ left: -380, top: -290 });
});

test('opening a tree reveals the neighbouring title without pushing the lead out of view', () => {
  const area = { left: 0, right: 800, top: 382, bottom: 846 };
  const lead = { left: 210, right: 450, top: 1114, bottom: 1314 };
  const first = { left: 520, right: 760, top: 964, bottom: 1140 };
  const { top } = wayTo(area, lead, [first]);
  expect(first.top - top).toBeGreaterThan(area.top);
  expect(lead.bottom - top).toBeLessThan(area.bottom);
  const tall = { ...first, top: 820 };
  expect(wayTo(area, lead, [tall])).toEqual(wayTo(area, lead));
});

test('the middle is that of the part in the window', () => {
  const area = { left: 100, right: 900, top: 500, bottom: 1100 };
  expect(seenOf(area, 1400, 160)).toEqual(area);
  expect(seenOf(area, 800, 160)).toEqual({ ...area, bottom: 800 });
  expect(seenOf({ ...area, top: -200, bottom: 400 }, 800, 160)).toEqual({ ...area, top: 0, bottom: 400 });
  // Only its edge can be seen, or nothing: then it counts as a whole.
  for (const height of [600, 300]) expect(seenOf(area, height, 160)).toEqual(area);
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
