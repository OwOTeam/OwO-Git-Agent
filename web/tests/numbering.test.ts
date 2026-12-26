import { expect, it } from 'vitest';
import type { Board, Card, SeenLine } from '../src/api/types';
import { cardNow, heldCard, idNow, type Seen } from '../src/lib/numbering';

const line = (id: string, numbering: number): Seen => ({ id, numbering, file: { path: 'TODO.md', line: 1, done: 0, all: 1 }, line: null });

it('an older id leads to the same line or nowhere', () => {
  // Of two lines "Tests", the first one became "[WIP] Tests".
  const board = { numbering: 4, moved: { first: 'wip', second: 'first', gone: null } };
  expect(idNow(board, line('first', 4))).toBe('first');
  expect(idNow(board, line('first', 3))).toBe('wip');
  expect(idNow(board, line('second', 3))).toBe('first');
  expect(idNow(board, line('other', 3))).toBe('other');
  expect(idNow(board, line('gone', 3))).toBe(null);
  // Only the last step is known.
  expect(idNow(board, line('other', 2))).toBe(null);
  expect(idNow(board, line('other', 5))).toBe(null);
});

it('only the ids of lines ever belong to something else', () => {
  const board = { numbering: 9, moved: {} };
  expect(idNow(board, { id: 'own', numbering: 1, file: null })).toBe('own');
  expect(idNow(board, { id: 'plan', numbering: 1, file: { path: 'PLAN.md', line: null, done: 0, all: 0 } })).toBe('plan');
});

it('the card of an older file of a conversation leads to the one that is left', () => {
  const board = { numbering: 9, moved: { older: 'whole' } };
  const card = (id: string, numbering: number) => idNow(board, { id, numbering, file: null });
  expect(card('older', 8)).toBe('whole');
  expect(card('whole', 8)).toBe('whole');
  expect(card('older', 9)).toBe('older');
  expect(card('older', 7)).toBe('older');
});

it('the card is the one on the newer board', () => {
  const cards = [{ id: 'wip', title: 'one' }, { id: 'first', title: 'two' }] as Card[];
  const board = { numbering: 1, moved: { first: 'wip', second: 'first' }, cards } as unknown as Board;
  expect(cardNow(board, line('first', 0))?.title).toBe('one');
  expect(cardNow(board, line('second', 0))?.title).toBe('two');
  expect(cardNow(board, line('nothing', 0))).toBe(undefined);
  expect(cardNow(null, line('first', 0))).toBe(undefined);
});

it('after more than one step, only a line with words of its own is found', () => {
  const text = (text: string, alone: boolean): SeenLine => ({ path: 'TODO.md', file: 'a', line: 1, text, alone });
  const cards = [
    { id: 'a', title: 'one', line: text('- [ ] Sort', true) },
    { id: 'b', title: 'two', line: text('- [ ] Tests', false) },
  ] as Card[];
  const board = { numbering: 5, moved: {}, cards } as unknown as Board;
  const held = (seen: SeenLine) => cardNow(board, { ...line('old', 1), line: seen })?.title;
  expect(held(text('- [ ] Sort', true))).toBe('one');
  // There were several then, or there are several now.
  expect(held(text('- [ ] Sort', false))).toBe(undefined);
  expect(held(text('- [ ] Tests', true))).toBe(undefined);
  expect(held({ ...text('- [ ] Sort', true), path: 'PLAN.md' })).toBe(undefined);
});

it('a window never goes over to another line with the same words', () => {
  // Two sections have it. The first one was deleted, and a new one came at the end.
  const card = (id: string, file: string, line: number, alone: boolean) =>
    ({ ...lineCard, id, line: { path: 'TODO.md', file, line, text: '- [ ] Tests', alone } }) as Card;
  const lineCard = { numbering: 0, file: { path: 'TODO.md', line: 4, done: 0, all: 1 } };
  const board = (cards: Card[]) => ({ numbering: 0, moved: {}, cards }) as unknown as Board;
  const held = card('second', 'before', 4, false);
  expect(heldCard(board([card('second', 'after', 4, false)]), held)).toEqual({ card: null, lost: 'unclear' });
  expect(heldCard(board([]), held)).toEqual({ card: null, lost: 'gone' });
  // It was the only one, and got a twin meanwhile.
  const only = card('second', 'before', 4, true);
  expect(heldCard(board([card('second', 'after', 4, false)]), only)).toEqual({ card: null, lost: 'unclear' });
  // In the same file, it is the same line. With words of its own, it is, too.
  expect(heldCard(board([card('second', 'before', 4, false)]), held).lost).toBe(null);
  expect(heldCard(board([card('second', 'after', 2, true)]), card('second', 'before', 4, true)).card?.line?.line).toBe(2);
});
