import { expect, it } from 'vitest';
import { sharesOf } from '../src/features/desks/quota';

const plan = { keep_session: 15, keep_week: 5 };
const five = { left: 33, minutes: 300, scope: null };

it('shows what is left as reported and keeps use on the same scale', () => {
  expect(sharesOf(plan, five)).toEqual({ left: 33, used: 67, keep: 15 });
  expect(sharesOf(plan, { ...five, left: 0 })).toEqual({ left: 0, used: 100, keep: 15 });
  expect(sharesOf(plan, { ...five, left: 100, minutes: 10_080 })).toEqual({ left: 100, used: 0, keep: 5 });
});

it('does not present a model, month or unknown limit as a reserve for the whole account', () => {
  for (const minutes of [300, 10_080]) {
    expect(sharesOf(plan, { ...five, minutes, scope: 'Opus' }).keep).toBe(0);
  }
  for (const minutes of [null, 60, 43_200]) expect(sharesOf(plan, { ...five, minutes }).keep).toBe(0);
  expect(sharesOf({ ...plan, keep_session: 0 }, five).keep).toBe(0);
});
