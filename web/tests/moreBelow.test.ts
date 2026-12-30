import { expect, test } from 'vitest';
import { hasMoreBelow } from '../src/parts/useMore';

test('bottom fade shows only while more content lies below the visible edge', () => {
  expect(hasMoreBelow({ scrollTop: 0, scrollHeight: 500, clientHeight: 300 })).toBe(true);
  expect(hasMoreBelow({ scrollTop: 198, scrollHeight: 500, clientHeight: 300 })).toBe(true);
  expect(hasMoreBelow({ scrollTop: 199, scrollHeight: 500, clientHeight: 300 })).toBe(false);
  expect(hasMoreBelow({ scrollTop: 200, scrollHeight: 500, clientHeight: 300 })).toBe(false);
  expect(hasMoreBelow({ scrollTop: 0, scrollHeight: 300, clientHeight: 300 })).toBe(false);
});
