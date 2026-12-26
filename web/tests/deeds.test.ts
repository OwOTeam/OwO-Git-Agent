import { beforeEach, expect, test, vi } from 'vitest';
import { askLater, countDeed, ENOUGH, isTimeToAsk, LATER, neverAsk, onDeed } from '../src/lib/deeds';

const kept = new Map<string, string>();
beforeEach(() => {
  kept.clear();
  vi.stubGlobal('localStorage', { getItem: (key: string) => kept.get(key) ?? null, setItem: (key: string, value: string) => kept.set(key, value) });
});
const doSome = (count: number) => Array.from({ length: count }, countDeed);

test('asks after enough was done, and much later once more', () => {
  const heard = vi.fn();
  const stop = onDeed(heard);
  doSome(ENOUGH - 1);
  expect(isTimeToAsk()).toBe(false);
  countDeed();
  expect(isTimeToAsk()).toBe(true);
  expect(heard).toHaveBeenCalledTimes(ENOUGH);
  stop();
  askLater();
  doSome(LATER - 1);
  expect(isTimeToAsk()).toBe(false);
  countDeed();
  expect(isTimeToAsk()).toBe(true);
  expect(heard).toHaveBeenCalledTimes(ENOUGH);
});

test('an answer is the last word', () => {
  doSome(ENOUGH);
  neverAsk();
  askLater();
  doSome(LATER * 2);
  expect(isTimeToAsk()).toBe(false);
});

test('begins again if the memory cannot be read', () => {
  kept.set('owo-star-question', 'x');
  countDeed();
  expect(JSON.parse(kept.get('owo-star-question')!)).toEqual({ done: 1, asksAt: ENOUGH });
});
