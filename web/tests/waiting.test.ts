import { expect, test } from 'vitest';
import { holdSpinner, isWaitingAfter, markStep } from '../src/logic/waiting';

test('an action stays busy while preparing, pauses only for a dialog opened after it, and ignores nested holds after inner closes', () => {
  const started = markStep();
  expect(isWaitingAfter(started)).toBe(false);

  const releaseOuter = holdSpinner();
  expect(isWaitingAfter(started)).toBe(true);

  const inside = markStep();
  expect(isWaitingAfter(inside)).toBe(false);

  const releaseInner = holdSpinner();
  expect(isWaitingAfter(started)).toBe(true);
  expect(isWaitingAfter(inside)).toBe(true);

  releaseInner();
  expect(isWaitingAfter(inside)).toBe(false);
  expect(isWaitingAfter(started)).toBe(true);

  releaseOuter();
  expect(isWaitingAfter(started)).toBe(false);
  expect(isWaitingAfter(null)).toBe(false);
});
