import { expect, it } from 'vitest';
import { planKind } from '../src/lib/plans';

it('names a subscription the way its owner does', () => {
  expect(['free', 'plus', 'pro', 'promax'].map(planKind)).toEqual(['free', 'Plus', 'Pro', 'Pro Max']);
  expect(['business', 'self_serve_business_prolite', 'enterprise', 'ent26', 'edu_plus'].map(planKind)).toEqual([
    'Business',
    'Business',
    'Enterprise',
    'Enterprise',
    'Edu',
  ]);
  // Rather nothing than a word from the inside of another program.
  expect([null, '', 'unknown', 'sci_plus'].map(planKind)).toEqual([null, null, null, null]);
});
