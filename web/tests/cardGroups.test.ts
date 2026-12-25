import { describe, expect, it } from 'vitest';
import type { Card, CardWorker } from '../src/api/types';
import { groupKey, groupsOf, inGroups, NOBODY, NO_MODEL, workersOf } from '../src/lib/cardGroups';
import { modelName } from '../src/lib/modelName';
import { translate } from '../src/i18n';
import { cardWho, workerName } from '../src/logic/cardWords';

const worker = (title: string, part: Partial<CardWorker> = {}): CardWorker => ({
  agent: 'claude',
  talk: title,
  task: null,
  title,
  model: null,
  at: '',
  claimed: false,
  ...part,
});
const card = (id: string, origin: Card['origin'], ...workers: CardWorker[]) => ({ id, title: id, origin, workers }) as Card;
const t = (key: string, values?: Record<string, string | number>) => translate('en', key, values);

describe('the name of a model', () => {
  it('is what people say', () => {
    expect(modelName('claude-opus-5-6')).toBe('Opus 5.6');
    expect(modelName('claude-opus-4-5-20251101')).toBe('Opus 4.5');
    expect(modelName('claude-sonnet-5[1m]')).toBe('Sonnet 5');
    expect(modelName('claude-3-5-haiku-20241022')).toBe('Haiku 3.5');
    expect(modelName('gpt-5-codex')).toBe('gpt-5-codex');
    expect(modelName('claude-')).toBe('claude-');
  });
});

describe('who works on a card', () => {
  const opus = worker('[WIP] Log in', { model: 'claude-opus-5-6' });

  it('names the agent, the model and the conversation, and guesses nothing', () => {
    expect(workerName(opus, t)).toBe('Claude Code – Opus 5.6 – Log in');
    expect(workerName({ agent: 'codex', title: '' }, t)).toBe('Codex');
  });

  it('does not repeat the title of the card', () => {
    expect(cardWho(card('Log in', 'talk', opus), t)).toBe('Claude Code – Opus 5.6');
    expect(cardWho(card('Sign on', 'talk', opus, worker('b')), t)).toBe('Claude Code – Opus 5.6 – Log in · 1 more conversation');
    expect(cardWho(card('Own', 'manual'), t)).toBe('');
  });

  it('is whoever got it, if it was only mentioned elsewhere', () => {
    const given = worker('Export', { agent: 'codex', claimed: true });
    expect(workersOf(card('x', 'leftover', opus, given))).toEqual([given]);
    expect(workersOf(card('x', 'talk', opus, given))).toHaveLength(2);
  });
});

describe('groups', () => {
  const cards = [
    card('own', 'manual'),
    card('a', 'talk', worker('a', { model: 'claude-opus-5-6' })),
    card('b', 'talk', worker('b', { agent: 'codex' })),
    card('c', 'file', worker('a', { model: 'claude-opus-5-6', claimed: true })),
  ];
  const ids = (list: Card[]) => list.map(({ id }) => id);

  it('keep their order, and what nobody works on comes last', () => {
    expect(ids(inGroups(cards, 'none'))).toEqual(['own', 'a', 'b', 'c']);
    expect(ids(inGroups(cards, 'agent'))).toEqual(['a', 'c', 'b', 'own']);
    expect(groupsOf(cards, 'model').map(({ key }) => key)).toEqual(['claude-opus-5-6', NO_MODEL, NOBODY]);
    expect(groupKey(cards[1]!, 'talk')).toBe(groupKey(cards[3]!, 'talk'));
  });
});
