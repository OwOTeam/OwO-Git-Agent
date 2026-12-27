import { expect, it } from 'vitest';
import type { Plan } from '../src/api/types';
import { planKind, planNews } from '../src/lib/plans';

it('names a subscription the way its owner does', () => {
  const name = (word: string | null) => planKind(word);
  expect(['free', 'plus', 'pro', 'promax'].map(name)).toEqual(['free', 'Plus', 'Pro', 'Pro Max']);
  expect(['business', 'self_serve_business_prolite', 'enterprise', 'ent26', 'edu_plus'].map(name)).toEqual([
    'Business',
    'Business',
    'Enterprise',
    'Enterprise',
    'Edu',
  ]);
  // Rather nothing than a word from the inside of another program.
  expect([null, '', 'unknown', 'sci_plus'].map(name)).toEqual([null, null, null, null]);
});

it('shortens known Antigravity tiers and keeps other names as given', () => {
  const name = (word: string | null) => planKind(word, 'antigravity');
  expect(['Google AI Pro', 'Google AI Ultra', 'Google AI Plus', 'Google AI Standard', 'Enterprise X', null].map(name))
    .toEqual(['Pro', 'Ultra', 'Plus', 'Google AI Standard', 'Enterprise X', null]);
});

const plan = (level: 'ok' | 'low' | 'empty', mood: string, watched = true) =>
  ({ agent: 'claude', watched, windows: [{ minutes: 300, scope: null, left: 15, level, resets_at: '2026-12-26T17:00:00Z', pace: { mood } }] }) as unknown as Plan;

it('says once that little is left, and again when nothing is', () => {
  const first = planNews([plan('low', 'enough')], {});
  expect(first.news.length).toBe(1);
  expect(planNews([plan('low', 'enough')], first.now).news).toEqual([]);
  expect(planNews([plan('empty', 'empty')], first.now).news.length).toBe(1);
  expect(planNews([plan('low', 'enough', false)], {})).toEqual({ now: {}, news: [] });
});

it('an alarm says it already', () => {
  const quiet = planNews([plan('low', 'short')], {});
  expect(quiet).toEqual({ now: {}, news: [] });
  // The alarm is over, and little is left all the same.
  expect(planNews([plan('low', 'enough')], quiet.now).news.length).toBe(1);
  // What was told before the alarm is not told again after it.
  const told = planNews([plan('low', 'enough')], {}).now;
  const during = planNews([plan('low', 'short')], told);
  expect(during).toEqual({ now: told, news: [] });
  expect(planNews([plan('low', 'enough')], during.now).news).toEqual([]);
  // That nothing is left is news in any case.
  expect(planNews([plan('empty', 'short')], told).news.length).toBe(1);
});
