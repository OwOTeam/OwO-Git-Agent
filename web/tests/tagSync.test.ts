import { expect, test } from 'vitest';
import type { ServerTags, Tag } from '../src/api/types';
import { compareTags, countTags } from '../src/lib/tagSync';

const here = (name: string, id: string): Tag => ({
  name,
  id,
  commit: id,
  annotated: false,
  signature: null,
  date: '2026-12-25T10:00:00Z',
  subject: 'feat: start',
});
const there = (name: string, id: string) => ({ name, id, commit: id, subject: null });
const answer = (tags: ServerTags['tags'], more: Partial<ServerTags> = {}): ServerTags => ({
  remote: 'origin',
  tags,
  checked_at: '2026-12-25T10:00:00Z',
  problem: null,
  ...more,
});
const states = (own: Tag[], server?: ServerTags) => compareTags(own, server).map(({ name, state }) => [name, state]);

test('says for every tag on which side it is', () => {
  const own = [here('v2', 'b'), here('v1', 'a'), here('test', 'c')];
  const server = answer([there('v1', 'a'), there('v2', 'x'), there('v0.9', 'd'), there('v0.10', 'e')]);
  expect(states(own, server)).toEqual([
    ['v2', 'different'],
    ['v1', 'same'],
    ['test', 'here'],
    // Those only there come last, the newest version first.
    ['v0.10', 'there'],
    ['v0.9', 'there'],
  ]);
  expect(countTags(compareTags(own, server))).toEqual({ same: 1, here: 1, there: 2, different: 1, unknown: 0 });
});

test('claims nothing without an answer', () => {
  const own = [here('v1', 'a')];
  expect(states(own)).toEqual([['v1', null]]);
  expect(states(own, answer([], { remote: null, checked_at: null }))).toEqual([['v1', null]]);
  const problem = { code: 'network_failed', detail: '' };
  expect(states(own, answer([], { checked_at: null, problem }))).toEqual([['v1', 'unknown']]);
  // What was found out earlier still says something. The page says from when it is.
  expect(states(own, answer([there('v1', 'a')], { problem }))).toEqual([['v1', 'same']]);
});
