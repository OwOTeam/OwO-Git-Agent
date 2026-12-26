import type { Client } from './client';
import { DEMO, demo, runners } from './directory';
import type { Outside } from './outside';
import { expect, type World } from './world';

/** A server from the directory: found, added, run, updated and removed. */
export async function useMcpMarket(api: Client, world: World, { directory }: Outside) {
  const { calls } = runners(world);
  expect((await api.call('get', '/mcp-market')).data).toMatchObject({ host: '127.0.0.1', agreed: false, asked: '' });
  expect((await api.call('get', '/mcp-market', { q: 'database' })).data.code).toBe('21010_mcp_market_off');
  expect(directory.asked).toEqual([]);
  await api.call('put', '/mcp-market', {}, { agreed: true });
  const found = (await api.call('get', '/mcp-market', { q: '数据库' })).data;
  expect(found).toMatchObject({ asked: 'database', translated: true, skipped: 1 });
  expect(found.servers.map((server: { refusal: string | null }) => server.refusal)).toEqual([null, null, null, 'other_kind']);

  const detail = (await api.call('get', '/mcp-market/detail', { name: DEMO })).data;
  const wish = { name: DEMO, hash: detail.hash, way: 'program', title: 'Demo SQL', answers: {} };
  expect((await api.call('post', '/mcp-market/add', {}, wish)).data.code).toBe('21013_mcp_setting_missing');
  const answers = { 'variable.SECRET_WORD': 'please' };
  const added = (await api.call('post', '/mcp-market/add', {}, { ...wish, answers })).data;
  const server = added.id;
  expect(added).toMatchObject({ on: false, has_secret: true, origin: { version: '2.4.1', ran: false } });
  const change = { name: 'Demo', reach: added.reach, on: true, allowed: [], secret: null };
  expect((await api.call('put', '/mcp-servers/{server}', { server }, change)).data.code).toBe('31016_mcp_never_ran');
  expect(calls()).toEqual([]);
  await api.call('post', '/mcp-servers/{server}/test', { server });
  expect(calls()[0]!.words).toEqual(['npx', '-y', '@example/demo-sql@2.4.1', '--read-only']);
  const changed = await api.call('put', '/mcp-servers/{server}', { server }, { ...change, fields: { SECRET_WORD: 'again' }, projects: [] });
  expect(changed.data).toMatchObject({ name: 'Demo', on: true });

  expect((await api.call('get', '/mcp-servers/{server}/update', { server })).data.code).toMatch(/_no_update$/);
  directory.entries = [demo('2.5.0')];
  const [news] = (await api.call('post', '/mcp-market/check')).data;
  expect(news.origin.news).toEqual({ kind: 'newer', version: '2.5.0' });
  const update = (await api.call('get', '/mcp-servers/{server}/update', { server })).data;
  const now = await api.call('post', '/mcp-servers/{server}/update', { server }, { hash: update.hash, answers: {} });
  expect(now.data).toMatchObject({ on: true, origin: { version: '2.5.0', news: null } });
  await api.call('delete', '/mcp-servers/{server}', { server });
  await api.call('put', '/mcp-market', {}, { agreed: false });
}
