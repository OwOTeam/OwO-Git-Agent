import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { BEAT, keepBeat } from '../src/lib/beat';

const page = { documentElement: { dataset: {} as Record<string, string> }, visibilityState: 'visible' };
const listeners = new Set<() => void>();
const show = (state: 'visible' | 'hidden') => {
  page.visibilityState = state;
  for (const listener of listeners) listener();
};
const beat = () => page.documentElement.dataset.beat;

beforeEach(() => {
  vi.useFakeTimers();
  page.documentElement.dataset = {};
  page.visibilityState = 'visible';
  vi.stubGlobal('document', {
    ...page,
    get visibilityState() {
      return page.visibilityState;
    },
    documentElement: page.documentElement,
    addEventListener: (_: string, listener: () => void) => listeners.add(listener),
    removeEventListener: (_: string, listener: () => void) => listeners.delete(listener),
  });
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  listeners.clear();
});

it('changes not faster than once in a second, and leaves nothing behind', () => {
  expect(BEAT).toBeGreaterThanOrEqual(1_000);
  const stop = keepBeat();
  const seen = [beat()];
  for (let time = 0; time < 3; time++) {
    vi.advanceTimersByTime(BEAT);
    seen.push(beat());
  }
  expect(seen).toEqual(['a', 'b', 'a', 'b']);
  stop();
  expect(beat()).toBeUndefined();
  expect(vi.getTimerCount()).toBe(0);
  expect(listeners.size).toBe(0);
});

it('stands still while nobody can see the page', () => {
  const stop = keepBeat();
  show('hidden');
  expect(vi.getTimerCount()).toBe(0);
  vi.advanceTimersByTime(BEAT * 10);
  expect(beat()).toBe('a');
  // Twice in a row, as when a window comes to the front.
  show('visible');
  show('visible');
  expect(vi.getTimerCount()).toBe(1);
  vi.advanceTimersByTime(BEAT);
  expect(beat()).toBe('b');
  stop();
});
