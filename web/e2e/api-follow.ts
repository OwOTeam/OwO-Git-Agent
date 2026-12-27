import type { On } from './api-parts';
import type { Client } from './client';
import { expect } from './world';

/** Agents outside, through their hooks. */
export async function useFollowing(api: Client, on: On) {
  await on('put', '/follow', {}, { on: true });
  const hooks = (await api.call('get', '/agents/hooks')).data;
  expect(hooks.projects).toHaveLength(1);
  expect(hooks.agents).toMatchObject([
    { agent: 'codex', state: 'off' },
    { agent: 'claude', state: 'off' },
  ]);
  expect((await api.call('get', '/agents/hooks/setup')).data).toMatchObject([
    { agent: 'codex', state: 'off', obstacle: null },
    // It is no program that says a version, and not on every system the same.
    { agent: 'claude', state: 'off', obstacle: expect.any(String) },
  ]);
  await api.call('put', '/agents/{agent}/hook', { agent: 'codex' }, { on: true });
  await api.call('put', '/agents/{agent}/hook', { agent: 'codex' }, { on: false });
  expect((await api.call('get', '/agents/news')).data).toMatchObject({ projects: [] });
  await api.call('get', '/agents/lamps');
  const answered = await on('post', '/board/desks/{agent}/{actor}/answered', { agent: 'codex', actor: 'gone' }, { since: 0 });
  expect(answered.data).toEqual({ answered: false });
  // The token of the interface is not the key of the hooks.
  const step = { who: { agent: 'codex', talk: 'a', helper: null }, at: 0, folder: '/', what: { kind: 'asked' } };
  expect((await api.call('post', '/agents/steps', {}, step)).data.code).toMatch(/_signed_out$/);
  await on('put', '/follow', {}, { on: false });

  // The other hook, which holds commands of Git.
  await on('put', '/hold', {}, { on: true });
  expect((await api.call('get', '/agents/hooks')).data).toMatchObject({ projects: [], held: [{}], holds: [{ state: 'off' }, { state: 'off' }] });
  await api.call('put', '/agents/{agent}/hold', { agent: 'codex' }, { on: true });
  await api.call('put', '/agents/{agent}/hold', { agent: 'codex' }, { on: false });
  const line = { who: { agent: 'codex', talk: 'a', helper: null }, folder: '/', line: 'git push', shell: 'posix' };
  expect((await api.call('get', '/agents/holds')).data.code).toMatch(/_signed_out$/);
  expect((await api.call('post', '/agents/holds', {}, line)).data.code).toMatch(/_signed_out$/);
  expect((await api.call('get', '/agents/missed')).data).toEqual([]);
  await api.call('post', '/agents/missed/seen', {}, { until: 0 });
  await on('put', '/hold', {}, { on: false });
}
