import type { Card } from '../api/types';
import { LANGUAGES, translate } from '../i18n';
import { readCardLabel, sameLabel } from './cardLabels';
import { modelName } from './modelName';
import { placeKey, placeOf, type Place } from './places';

/** What a search can be narrowed to. Written in English, like the marks in titles: `label:api`. */
export const KINDS = ['label', 'agent', 'model', 'file', 'stage', 'state', 'talk'] as const;
export type Kind = (typeof KINDS)[number];

export interface Condition {
  kind: Kind;
  value: string;
}

export const STATES = ['waiting', 'paused', 'news', 'alike', 'edited'] as const;
export type State = (typeof STATES)[number];

/** The columns as the interface calls them in any language, and in the marks. */
const placeNames = (place: Place) => [place, ...LANGUAGES.map(({ id }) => translate(id, placeKey(place)))];

const plain = (text: string) => text.normalize('NFKC').toLowerCase();

export interface Query {
  words: string[];
  conditions: Condition[];
}

const PIECES = /(?:([a-z]+):)?(?:"([^"]*)"?|(\S+))/gi;
const isKind = (text: string | undefined) => KINDS.some((kind) => kind === text?.toLowerCase());

/** What was typed without the conditions, with its capitals and quotation marks. */
export const wordsOf = (text: string) =>
  [...text.matchAll(PIECES)]
    .filter(([whole, kind]) => !isKind(kind) && !(whole.endsWith(':') && isKind(whole.slice(0, -1))))
    .map(([whole]) => whole)
    .join(' ');

/** `label:api "log in" error` as words and conditions. A condition without a value is still being typed. */
export function readQuery(text: string): Query {
  const query: Query = { words: [], conditions: [] };
  const pieces = text.matchAll(PIECES);
  for (const [whole, kind, quoted, single] of pieces) {
    const value = (quoted ?? single ?? '').trim();
    const known = KINDS.find((one) => one === kind?.toLowerCase());
    if (known) {
      if (value) query.conditions.push({ kind: known, value });
    } else if (!KINDS.some((one) => value.toLowerCase() === `${one}:`)) {
      // `http://…` is no condition.
      const word = kind ? whole.replaceAll('"', '') : value;
      if (word) query.words.push(plain(word));
    }
  }
  return query;
}

/** The text without this condition. Everything else in it stays as it was typed. */
export const without = (text: string, condition: Condition) =>
  text
    .replace(PIECES, (piece) => (readQuery(piece).conditions.some((one) => sameCondition(one, condition)) ? '' : piece))
    .replace(/\s+/g, ' ')
    .trimStart();

export const sameCondition = (one: Condition, other: Condition) =>
  one.kind === other.kind && plain(one.value) === plain(other.value);

export function statesOf(card: Card): State[] {
  const open = card.stage === 'doing' || card.stage === 'planned';
  return STATES.filter((state) => {
    if (state === 'news') return card.news;
    if (state === 'alike') return card.alike !== null;
    if (state === 'edited') return card.edited;
    return open && card.reason === state;
  });
}

export function meets(card: Card, { kind, value }: Condition): boolean {
  const wanted = plain(value);
  switch (kind) {
    case 'label':
      return card.labels.some((label) => sameLabel(label, value));
    case 'agent':
      return card.workers.some((worker) => worker.agent.startsWith(wanted));
    case 'model':
      return card.workers.some(({ model }) => model && plain(`${model}\n${modelName(model)}`).includes(wanted));
    case 'file':
      return card.file !== null && plain(card.file.path).includes(wanted);
    case 'stage':
      return placeNames(placeOf(card)).some((name) => plain(name) === wanted);
    case 'state':
      return statesOf(card).some((state) => state === wanted);
    case 'talk':
      return card.workers.some((worker) => worker.talk === value || plain(worker.title).includes(wanted));
  }
}

/** Where a word can be found, besides what everybody sees on the card. */
export type Spot = 'step' | 'talk' | 'file' | 'finished' | 'reason' | 'content';

export interface Found {
  card: Card;
  /** The first place that is not visible on the card. */
  because: { spot: Spot; text: string } | null;
}

/** What the search knows about a card from elsewhere: words of the interface, and what its conversations say. */
export interface More {
  line: (card: Card) => string;
  /** Why it is in its column, as its window says. */
  reason: (card: Card) => string;
  /** By the id of the card. */
  content: Map<string, string>;
}

/**
 * The cards that fit. Every word has to be somewhere. Of labels, a card needs
 * all; of the other conditions, one of each kind, because it is in one column only.
 */
export function search(cards: Card[], { words, conditions }: Query, more: More): Found[] {
  const kinds = KINDS.map((kind) => conditions.filter((condition) => condition.kind === kind)).filter((group) => group.length);
  return cards.flatMap((card) => {
    const fits = kinds.every((group) =>
      group[0]!.kind === 'label' ? group.every((one) => meets(card, one)) : group.some((one) => meets(card, one)),
    );
    if (!fits) return [];
    const labels = card.labels.map((label) => readCardLabel(label).name);
    const seen = plain([card.title, card.note, ...labels, ...placeNames(placeOf(card)), more.line(card)].join('\n'));
    const hidden: [Spot, string][] = [
      ...card.open_steps.map((step): [Spot, string] => ['step', step]),
      ...card.finished.map((entry): [Spot, string] => ['finished', [entry.title, entry.note].filter(Boolean).join(': ')]),
      ...card.workers.map((worker): [Spot, string] => ['talk', worker.title]),
      ['file', card.file?.path ?? ''],
      ['reason', more.reason(card)],
    ];
    const content = more.content.get(card.id);
    let because: Found['because'] = null;
    for (const word of words) {
      if (seen.includes(word)) continue;
      const place = hidden.find(([, text]) => plain(text).includes(word));
      if (place) because ??= { spot: place[0], text: place[1] };
      else if (content !== undefined) because ??= { spot: 'content', text: content };
      else return [];
    }
    return [{ card, because }];
  });
}

export interface Proposal extends Condition {
  count: number;
}

const MOST_PROPOSALS = 8;

/** Rank before truncating. A title prefix like [WIP-api] isn't part of the name. */
function relevance(name: string, words: string[]) {
  if (!words.length) return 0;
  const text = plain(name).trim().replace(/\s+/g, ' ');
  const phrase = words.join(' ');
  if (text === phrase || text.replace(/^(\[[^\]]+\]\s*)+/, '') === phrase) return 0;
  if (text.includes(phrase)) return 1;
  if (words.every((word) => text.includes(word))) return 2;
  return 3;
}

/** Conditions that fit what is typed and would leave some cards, the most useful first. */
export function propose(cards: Card[], typed: string, used: Condition[]): Proposal[] {
  const found = new Map<string, Proposal>();
  const count = (kind: Kind, value: string) => {
    const key = `${kind}:${plain(value)}`;
    const known = found.get(key);
    if (known) known.count += 1;
    else found.set(key, { kind, value, count: 1 });
  };
  for (const card of cards) {
    for (const label of card.labels) count('label', readCardLabel(label).name);
    for (const agent of new Set(card.workers.map((worker) => worker.agent))) count('agent', agent);
    for (const model of new Set(card.workers.flatMap(({ model }) => (model ? [modelName(model)] : [])))) count('model', model);
    for (const title of new Set(card.workers.map((worker) => worker.title))) if (title) count('talk', title);
    if (card.file) count('file', card.file.path.slice(card.file.path.lastIndexOf('/') + 1));
    count('stage', placeOf(card));
    for (const state of statesOf(card)) count('state', state);
  }
  // `label:a` proposes labels only, and `a` everything with it.
  const last = /(?:([a-z]+):)?(\S*)$/i.exec(typed)!;
  const kind = KINDS.find((one) => one === last[1]?.toLowerCase());
  const words = kind ? [plain(last[2] ?? '')] : readQuery(typed).words;
  const wanted = words.at(-1) ?? '';
  const names = ({ kind, value }: Proposal) => (kind === 'stage' ? placeNames(value as Place) : [value]);
  const fits = (one: Proposal) =>
    !used.some((other) => sameCondition(one, other)) &&
    (!kind || one.kind === kind) &&
    names(one).some((name) => plain(name).includes(wanted));
  const rank = (one: Proposal) => KINDS.indexOf(one.kind);
  return [...found.values()]
    .filter(fits)
    .map((item) => ({ item, score: Math.min(...names(item).map((name) => relevance(name, words))) }))
    .sort(({ item: a, score }, { item: b, score: other }) =>
      score - other || rank(a) - rank(b) || b.count - a.count || a.value.localeCompare(b.value))
    .slice(0, MOST_PROPOSALS)
    .map(({ item }) => item);
}

/** Without the condition that was just chosen from the list. */
export const withoutLast = (typed: string) => typed.replace(/(?:[a-z]+:)?\S*$/i, '').trimStart();

/** A text in pieces, and which of them were searched for. */
export function pieces(text: string, words: string[]): { text: string; hit: boolean }[] {
  const wanted = words.filter(Boolean).sort((a, b) => b.length - a.length);
  if (!wanted.length) return [{ text, hit: false }];
  const pattern = new RegExp(`(${wanted.map((word) => word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')})`, 'gi');
  return text
    .split(pattern)
    .map((piece, index) => ({ text: piece, hit: index % 2 === 1 }))
    .filter((piece) => piece.text);
}

/** How many cards are in a column. During a search, also how many there are without it. */
export const countOf = ({ count, total }: { count: number; total: number }) =>
  count === total ? `${count}` : `${count}/${total}`;
