import { describe, expect, it } from 'vitest';
import type { Board, Card } from '../src/api/types';
import { pieces, propose, readQuery, search, without, withoutLast, wordsOf, type More } from '../src/lib/boardSearch';
import { translate } from '../src/i18n';
import { addedCard } from '../src/logic/boardFinder';
import { cardReason, needsTick } from '../src/logic/cardWords';
import { cleanLabel, labelsOf, readCardLabel } from '../src/lib/cardLabels';

const card = (id: string, part: Partial<Card>) =>
  ({
    id,
    title: id,
    note: '',
    stage: 'planned',
    origin: 'talk',
    reason: null,
    labels: [],
    weight: 0,
    open_steps: [],
    sources: [],
    file: null,
    unsorted: false,
    edited: false,
    alike: null,
    news: false,
    finished: [],
    workers: [],
    ...part,
  }) as unknown as Card;

const worker = (title: string, agent: 'claude' | 'codex' = 'claude', model: string | null = null) => ({
  agent,
  talk: `id of ${title}`,
  task: null,
  title,
  model,
  at: '',
  claimed: false,
});
const CARDS = [
  card('Sign-in', { labels: ['!!backend', 'api'], stage: 'doing', reason: 'waiting', workers: [worker('Accounts', 'claude', 'claude-opus-5-6')] }),
  card('用户列表', { note: '按最后登录排序', labels: ['api'], stage: 'done', workers: [worker('列表', 'codex')] }),
  card('Export', { file: { path: 'docs/TODO.md', line: 3, done: 0, all: 0 }, open_steps: ['Choose the columns'], origin: 'file' }),
  card('Old', { stage: 'archived', news: true }),
];
const more: More = { line: (card) => (card.file ? 'Read from a file' : ''), reason: () => '', content: new Map([['Old', '…the invoice was wrong…']]) };
const quiet: More = { ...more, content: new Map() };
const find = (text: string, known = quiet) => search(CARDS, readQuery(text), known).map((found) => found.card.id);

describe('the search of the board', () => {
  it('reads words, sentences and conditions', () => {
    expect(readQuery('Log "Sign in" label:api file:"my list.md" stage: http://x')).toEqual({
      words: ['log', 'sign in', 'http://x'],
      conditions: [
        { kind: 'label', value: 'api' },
        { kind: 'file', value: 'my list.md' },
      ],
    });
  });

  it('finds words wherever they are, and says where', () => {
    expect(find('登录')).toEqual(['用户列表']);
    expect(find('SIGN')).toEqual(['Sign-in']);
    const [found] = search(CARDS, readQuery('columns export'), more);
    expect(found).toMatchObject({ card: { id: 'Export' }, because: { spot: 'step', text: 'Choose the columns' } });
    expect(search(CARDS, readQuery('accounts'), more)[0]!.because).toEqual({ spot: 'talk', text: 'Accounts' });
    expect(search(CARDS, readQuery('invoice'), more)[0]!.because!.spot).toBe('content');
    expect(search(CARDS, readQuery('read planned'), quiet)).toMatchObject([{ card: { id: 'Export' }, because: null }]);
    expect(find('nothing like this', more)).toEqual(['Old']);
    expect(find('nothing like this')).toEqual([]);
  });

  it('needs all labels, and one of the other kinds', () => {
    expect(find('label:API')).toEqual(['Sign-in', '用户列表']);
    expect(find('label:api label:backend')).toEqual(['Sign-in']);
    expect(find('stage:done stage:归档')).toEqual(['用户列表', 'Old']);
    expect(find('stage:Erledigt agent:codex')).toEqual(['用户列表']);
    expect(find('file:todo.md')).toEqual(['Export']);
    expect(find('state:waiting')).toEqual(['Sign-in']);
    expect(find('state:news')).toEqual(['Old']);
    expect(find('model:"opus 5.6"')).toEqual(['Sign-in']);
    expect(find('model:claude-opus')).toEqual(['Sign-in']);
    expect(find('talk:列表')).toEqual(['用户列表']);
  });

  it('proposes what is there', () => {
    expect(propose(CARDS, '', [])[0]).toEqual({ kind: 'label', value: 'api', count: 2 });
    expect(propose(CARDS, 'x label:b', []).map((one) => one.value)).toEqual(['backend']);
    expect(propose(CARDS, '完', []).map((one) => one.value)).toEqual(['done']);
    expect(propose(CARDS, 'label:', [{ kind: 'label', value: 'API' }]).map((one) => one.value)).toEqual(['backend']);
    expect(propose(CARDS, 'model:', [])).toEqual([{ kind: 'model', value: 'Opus 5.6', count: 1 }]);
    expect(propose(CARDS, 'talk:acc', []).map((one) => one.value)).toEqual(['Accounts']);
    expect(withoutLast('sign label:b')).toBe('sign ');
  });

  it('marks what was found, whatever the signs in it', () => {
    expect(pieces('A (b) a', ['a', '(b'])).toEqual([
      { text: 'A', hit: true },
      { text: ' ', hit: false },
      { text: '(b', hit: true },
      { text: ') ', hit: false },
      { text: 'a', hit: true },
    ]);
    expect(pieces('abc', [])).toEqual([{ text: 'abc', hit: false }]);
  });
});

describe('labels', () => {
  it('have their importance in front', () => {
    expect(readCardLabel('！！api')).toEqual({ name: 'api', weight: 2 });
    expect(readCardLabel('!!!!api').weight).toBe(3);
  });

  it('are quiet if the user says so, and the card speaks if they do not', () => {
    const of = (weight: number) => labelsOf(card('x', { labels: ['!!a', 'b'], weight: weight as 0 }));
    expect(of(2)).toEqual({ labels: [{ name: 'a', weight: 2 }, { name: 'b', weight: 0 }], own: 0 });
    expect(of(0)).toEqual({ labels: [{ name: 'a', weight: 0 }, { name: 'b', weight: 0 }], own: 0 });
    expect(of(3).own).toBe(3);
  });
});

describe('what is typed besides the conditions', () => {
  it('keeps capitals for a new card', () => {
    expect(wordsOf('label:api Export "User List" stage:')).toBe('Export "User List"');
    expect(wordsOf('see http://localhost now')).toBe('see http://localhost now');
    expect(wordsOf('label:api')).toBe('');
  });
});

it('reads a label the way it can stand in a mark', () => {
  expect(cleanLabel(' ！！ back-end ')).toBe('!!back end');
  expect(cleanLabel('!!!!!api')).toBe('!!!api');
  expect(cleanLabel(' [] ')).toBe('');
  expect(cleanLabel('用户')).toBe('用户');
  expect(cleanLabel('a'.repeat(40))).toHaveLength(24);
});

it('takes one condition out of the text and leaves the rest', () => {
  const text = 'label:api sign "two words" label:web model:"Opus 5"';
  expect(without(text, { kind: 'label', value: 'API' })).toBe('sign "two words" label:web model:"Opus 5"');
  expect(without(text, { kind: 'model', value: 'opus 5' }).trim()).toBe('label:api sign "two words" label:web');
  expect(without(text, { kind: 'label', value: 'sign' })).toBe(text);
});

it('ranks names, whole phrases, all words and then last-word completions before the limit', () => {
  const values = ['Old notes', 'Notes without a network', 'Notes: the sort', 'How to sort the notes', '[WIP-Dev] Sort the notes'];
  const cards = values.map((value) => card(value, { workers: [worker(value)] }));
  cards.push(card('partial', { labels: Array.from({ length: 10 }, (_, at) => `notes${at}`) }));
  const names = (query: string) => propose(cards, query, []).map((one) => one.value);
  expect(names('Sort the NOTES').slice(0, 3)).toEqual(values.slice(2).reverse());
  expect(names('label:api "Sort the notes"')[0]).toBe(values[4]);
  expect(names('talk:notes')).toContain('Old notes');
});

it('file marks and manually finished checkboxes never cite a conversation title', () => {
  const file = CARDS[2]!;
  const t = (key: string) => translate('en', key);
  for (const reason of ['marked', 'waiting', 'paused']) {
    expect(cardReason({ ...file, reason }, t)).toBe('The file contains a status mark.');
    const moved = { ...file, reason, stage: 'done' as const };
    expect(needsTick(moved)).toBe(true);
    expect(cardReason(moved, t)).toBe('Not ticked in file');
    expect(needsTick({ ...moved, reason: 'ticked' })).toBe(false);
  }
  expect(cardReason({ ...CARDS[0]!, reason: 'marked' }, t)).toContain('conversation');
});

it('finds the new card even if an old one has the same title or changed its id', () => {
  const old = { ...CARDS[2]!, numbering: 1 };
  const moved = { ...old, id: 'moved', numbering: 2 };
  const added = { ...old, id: 'added', numbering: 2 };
  const next = { cards: [moved, added], numbering: 2, moved: { [old.id]: moved.id } } as Board;
  expect(addedCard([old], next, true, 'Export')).toBe(added);
  expect(addedCard([old], next, false, 'Export')).toBeUndefined();
  const local = card('local', { title: 'Export', origin: 'manual' });
  expect(addedCard([old], { ...next, cards: [...next.cards, local] }, false, '[API] Export')).toBe(local);
});
