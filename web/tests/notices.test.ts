import { expect, test } from 'vitest';
import { LANGUAGES, translate } from '../src/i18n';
import { latestNotice, timeFor, withNew, without, type Notice } from '../src/lib/notices';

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
  expect(latestNotice(list)).toBe(3);
  expect(latestNotice([])).toBe(0);
});

test('what needs a decision has more time, and a problem all of it', () => {
  expect(timeFor(notice(1))).toBe(2_000);
  expect(timeFor(notice(1, { tone: 'info' }))).toBe(4_000);
  expect(timeFor(notice(1, { action: { label: 'Undo', run: () => {} } }))).toBe(12_000);
  expect(timeFor(notice(1, { text: 'Read this too' }))).toBe(12_000);
  expect(timeFor(notice(1, { tone: 'attention', action: { label: 'Open', run: () => {} } }))).toBe(12_000);
  expect(timeFor(notice(1, { stays: true }))).toBeNull();
  expect(timeFor(notice(1, { tone: 'problem' }))).toBeNull();
});

test('failures of different actions or projects are told apart, keeping the original note', () => {
  const failure = (id: number, project: string, operation: string) =>
    notice(id, { tone: 'problem', title: 'Changes would be lost', note: 'main', project, operation });
  const one = withNew([], failure(1, 'shop', 'Revert'));
  const two = withNew(one, failure(2, 'shop', 'Cherry-pick'));
  const three = withNew(two, failure(3, 'code', 'Cherry-pick'));
  expect(three.map(({ note }) => note)).toEqual([
    'shop · Revert · main',
    'shop · Cherry-pick · main',
    'code · Cherry-pick · main',
  ]);
  expect(rows(withNew(three, failure(4, 'shop', 'Revert')))).toBe('4 2 3');
});

for (const { id } of LANGUAGES) {
  test(`switching an agent twice shows only its current state in ${id}`, () => {
    const reading = (n: number, names: string, on: boolean) =>
      notice(n, { title: translate(id, on ? 'sources.allowed' : 'sources.stopped', { names }) });
    const list = [reading(1, 'Codex', false), reading(2, 'Claude', false)];
    const result = withNew(list, reading(3, 'Codex', true));
    expect(rows(result)).toBe('3 2');
    expect(rows(without(result, 1))).toBe('3 2');
    expect(rows(withNew(result, reading(4, 'Codex', false)))).toBe('4 2');
  });
}

test('same labels do not merge unrelated switches', () => {
  const first = notice(1, { title: 'Off', replace: 'first' });
  const second = notice(2, { title: 'Off', replace: 'second' });
  const both = withNew([first], second);
  expect(rows(both)).toBe('1 2');
  expect(rows(withNew(both, notice(3, { title: 'On', replace: 'second' })))).toBe('1 3');
});
