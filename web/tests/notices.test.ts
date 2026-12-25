import { expect, test } from 'vitest';
import { timeFor, withNew, without, type Notice } from '../src/lib/notices';

const notice = (id: number, more: Partial<Notice> = {}): Notice => ({ id, tone: 'ok', title: `message ${id}`, ...more });
const all = (...ids: number[]) => ids.reduce<Notice[]>((list, id) => withNew(list, notice(id)), []);
/** Held places in brackets. */
const rows = (list: Notice[]) => list.map((one) => (one.gone ? `(${one.id})` : `${one.id}`)).join(' ');

test('no message moves while it is shown', () => {
  expect(rows(all(1, 2, 3))).toBe('1 2 3');
  // The oldest makes room, but its place stays.
  expect(rows(all(1, 2, 3, 4))).toBe('(1) 2 3 4');
  expect(rows(without(all(1, 2, 3), 1))).toBe('(1) 2 3');
  expect(rows(withNew(without(all(1, 2), 1), notice(3)))).toBe('(1) 2 3');
});

test('places are only held for something below them', () => {
  expect(rows(without(all(1, 2), 2))).toBe('1');
  expect(rows(without(without(all(1, 2, 3), 2), 3))).toBe('1');
  expect(without(without(all(1, 2), 1), 2)).toEqual([]);
  // Many in a row would end up below the window.
  expect(rows(all(1, 2, 3, 4, 5))).toBe('3 4 5');
});

test('the same message again stays where it is', () => {
  const list = withNew(all(1, 2), notice(3, { title: 'message 1' }));
  expect(rows(list)).toBe('3 2');
});

test('what needs a decision has more time, and a problem all of it', () => {
  expect(timeFor(notice(1))).toBe(4_000);
  expect(timeFor(notice(1, { tone: 'attention', action: { label: 'Open', run: () => {} } }))).toBe(12_000);
  expect(timeFor(notice(1, { stays: true }))).toBeNull();
  expect(timeFor(notice(1, { tone: 'problem' }))).toBeNull();
});
