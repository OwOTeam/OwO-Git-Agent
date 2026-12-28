import { expect, it } from 'vitest';
import { serverPlaceError } from '../src/logic/servers';

it('only describes the kind of address submitted, while it is still current', () => {
  const url = { kind: 'address', url: 'docs' } as const;
  const command = { kind: 'program', line: 'docs' } as const;
  const bad = 'mcp_bad_address';
  expect(serverPlaceError(bad, url, 'address', ' docs ')).toBe('servers.bad_url');
  expect(serverPlaceError(bad, command, 'program', 'docs')).toBe('servers.bad_line');
  expect(serverPlaceError(bad, url, 'program', 'docs')).toBeUndefined();
  expect(serverPlaceError(bad, url, 'address', 'changed')).toBeUndefined();
  expect(serverPlaceError('other', url, 'address', 'docs')).toBeUndefined();
});
