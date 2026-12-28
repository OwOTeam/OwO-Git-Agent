import { expect, it, vi } from 'vitest';
import { missingProviderKey } from '../src/logic/models';

vi.mock('../src/logic/requests', () => ({}));

it('requires a nonblank key only for providers without any other key source', () => {
  const cloud = { needs_key: true, plan: false, key_place: null };
  expect(missingProviderKey(cloud, ' \t')).toBe(true);
  expect(missingProviderKey(cloud, 'test-only')).toBe(false);
  for (const key_place of ['file', 'keyring', 'environment'] as const) {
    expect(missingProviderKey({ ...cloud, key_place }, '')).toBe(false);
  }
  expect(missingProviderKey({ ...cloud, needs_key: false }, '')).toBe(false);
  expect(missingProviderKey({ ...cloud, plan: true }, '')).toBe(false);
});
