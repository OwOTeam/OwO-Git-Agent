import { expect, test, vi } from 'vitest';
import { isNewer, rememberVersion, wasOlder } from '../src/lib/lastVersion';

test('knows whether this window had an older version', () => {
  const kept = new Map<string, string>();
  vi.stubGlobal('localStorage', { getItem: (key: string) => kept.get(key) ?? null, setItem: (key: string, value: string) => kept.set(key, value) });
  expect(wasOlder('1.1.0')).toBe(false);
  rememberVersion('1.1.0');
  expect(wasOlder('1.1.0')).toBe(false);
  expect(wasOlder('1.10.0')).toBe(true);
  // Going back to an older one is nothing to celebrate.
  expect(wasOlder('1.0.9')).toBe(false);
  expect(isNewer('2.0.0', '1.9.9')).toBe(true);
});
