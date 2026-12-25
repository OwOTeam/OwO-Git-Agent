import { expect, test } from 'vitest';
import type { TalkPage } from '../src/api/types';
import { reaches, spotOf } from '../src/lib/talkSpot';

const said = (at: string, text: string): TalkPage['messages'][number] => ({ role: 'agent', at, text, tools: [] });

const messages = [
  said('2026-12-10T08:00:00Z', 'Export the orders'),
  said('2026-12-10T10:00:00Z', 'Sort the list'),
  said('2026-12-10T10:01:00Z', '## Not done yet\n- **Export** the `orders`: which format?'),
  said('2026-12-10T11:00:00Z', '> Export the orders: which format?\nCSV'),
];

test('finds the words a card is based on, and not a quote of them', () => {
  const quote = 'Not done yet\nExport the orders: which format?';
  expect(spotOf(messages, { at: '2026-12-10T10:00:00Z', quote })).toBe(2);
  // Without the words, the time is the best that is left.
  expect(spotOf(messages, { at: '2026-12-10T10:00:00Z', quote: 'gone' })).toBe(1);
  expect(spotOf(messages, { at: '2026-12-11', quote })).toBe(-1);
});

test('says whether earlier messages are needed', () => {
  expect(reaches({ messages, first: 40 }, '2026-12-10T10:00:00Z')).toBe(true);
  expect(reaches({ messages: messages.slice(2), first: 42 }, '2026-12-10T10:00:00Z')).toBe(false);
  expect(reaches({ messages: [], first: 0 }, '2026-12-10T10:00:00Z')).toBe(true);
});
