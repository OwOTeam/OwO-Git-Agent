import { expect, test } from 'vitest';
import type { Transfer } from '../src/api/transfers';
import { translate } from '../src/i18n';
import { atMost, hasSyncButton, isLate, isWorthShowing, reached, segmentAt, segmentsOf, sortOf, takesLong, timeLeft, wasCut } from '../src/lib/transfers';

const push: Transfer = {
  id: 1,
  project: 'shop',
  kind: 'push',
  rehearsal: false,
  step: 'uploading',
  done: 50,
  total: 200,
  bytes: 40_000_000,
  speed: 2_000_000,
  load: { bytes: 120_000_000, commits: 3, files: 9, largest: null },
  remote: null,
  running: 20,
  silent: 0,
  can_stop: true,
  stopping: false,
  end: null,
};

test('every step has its place among the four', () => {
  const at = (kind: Transfer['kind'], step: Transfer['step']) => segmentAt({ ...push, kind, step });
  expect(['rehearsing', 'hook', 'packing', 'uploading', 'server', 'asking'].map((step) => at('push', step as Transfer['step']))).toEqual([0, 0, 1, 2, 3, 3]);
  expect(['waiting', 'connecting', 'packing', 'downloading', 'finishing', 'files'].map((step) => at('pull', step as Transfer['step']))).toEqual([0, 0, 1, 2, 3, 3]);
  // A pull is tried out after it has fetched, so it does not go back to the start.
  expect(at('pull', 'rehearsing')).toBe(3);
});

test('the ring is as full as Git says', () => {
  expect(reached(push)).toEqual({ done: 2, part: 0.25, late: false });
  expect(reached({ ...push, done: null, total: null }).part).toBe(0);
});

test('silence is only a warning while data should come or go', () => {
  const silent = { ...push, silent: 30 };
  expect(isLate(silent)).toBe(true);
  expect(isLate({ ...push, silent: 29 })).toBe(false);
  expect(isLate({ ...silent, step: 'server' })).toBe(false);
  expect(takesLong({ ...silent, step: 'server' })).toBe(true);
  expect(isLate({ ...silent, stopping: true })).toBe(false);
  // A check of the project says nothing for minutes, and that is no fault of the network.
  expect(isLate({ ...silent, step: 'hook' })).toBe(false);
  expect(takesLong({ ...silent, step: 'hook' })).toBe(true);
});

test('a limit that was too low is not shown, nor what follows from it', () => {
  expect(timeLeft(push)).toBe(40);
  const over = { ...push, bytes: 121_000_000 };
  expect(atMost(over)).toBe(null);
  expect(timeLeft(over)).toBe(null);
  expect(timeLeft({ ...push, speed: null })).toBe(null);
});

test('what is over in a moment does not flash up', () => {
  expect(isWorthShowing({ ...push, running: 0 })).toBe(false);
  expect(isWorthShowing(push)).toBe(true);
  expect(isWorthShowing({ ...push, end: { outcome: 'done', ago: 0, error: null, detail: '', bytes: null, updated: 0 } })).toBe(false);
});

test('only what came from the remote that failed was cut off', () => {
  const end = { outcome: 'failed', ago: 0, error: 'git_network', detail: '', bytes: 3_000_000, updated: 0 } as const;
  const fetch = { ...push, kind: 'fetch', load: null, bytes: 20_000_000 } as const;
  expect(wasCut({ ...fetch, end })).toBe(true);
  // Everything is from the first one, and the second one could not be reached.
  expect(wasCut({ ...fetch, end: { ...end, bytes: null, updated: 1 } })).toBe(false);
  expect(wasCut({ ...fetch, end: { ...end, error: 'git_failed' } })).toBe(false);
  expect(wasCut(fetch)).toBe(false);
});

test('two operations of one project are told apart', () => {
  const trial: Transfer = { ...push, id: 2, rehearsal: true };
  expect(sortOf(push)).toBe(sortOf(trial));
  expect(sortOf(push)).not.toBe(sortOf({ ...push, kind: 'fetch' }));
});

test('new entries reuse the upload and download segments with distinct results', () => {
  const kinds = ['publish', 'tag', 'wiki', 'submodule'] as const;
  expect(kinds.map(segmentsOf)).toEqual([
    segmentsOf('push'), segmentsOf('push'), segmentsOf('fetch'), segmentsOf('fetch'),
  ]);
  expect(kinds.map(hasSyncButton)).toEqual([false, false, false, false]);
  expect(new Set(['push' as const, ...kinds].map((kind) => sortOf({ ...push, kind }))).size).toBe(5);
  expect(segmentAt({ ...push, kind: 'tag', step: 'checking' })).toBe(0);
  expect(segmentAt({ ...push, kind: 'submodule', step: 'files', item: { number: 2, count: 5 } })).toBe(3);
});

test('the submodule position is one-based in each language', () => {
  const place = { number: 2, all: 5 };
  expect(translate('zh-CN', 'transfer.submodule_number', place)).toBe('第 2 个，共 5 个');
  expect(translate('en', 'transfer.submodule_number', place)).toBe('Submodule 2 of 5');
  expect(translate('de', 'transfer.submodule_number', place)).toBe('Submodul 2 von 5');
});
