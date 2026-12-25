import type { Client } from './client';
import { LINE } from './slowly';
import { expect, type World } from './world';

/** A fetch from a server that never answers: seen while it waits, stopped, and too late to stop. */
export async function useTransfers(api: Client, world: World) {
  const repo = world.repo('waiting');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  repo.git('remote', 'add', 'origin', 'ssh://server/never-log-this/a.git');
  repo.git('config', 'ssh.variant', 'simple');
  repo.git('config', 'core.sshCommand', `'${LINE}' --silent`);
  const { id } = (await api.call('post', '/projects', {}, { paths: [repo.path] })).data[0].repo;

  type Seen = { id: number; project: string; step: string };
  const look = async () => ((await api.call('get', '/transfers')).data as Seen[]).find(({ project }) => project === id);
  const fetching = api.call('post', '/projects/{id}/fetch', { id });
  await expect.poll(async () => (await look())?.step).toBe('connecting');
  const waiting = (await look())!;
  expect(waiting).toMatchObject({ kind: 'fetch', bytes: null, load: null, can_stop: true, end: null });
  const stop = () => api.call('post', '/transfers/{number}/stop', { number: String(waiting.id) });
  expect((await stop()).status).toBe(204);
  expect((await fetching).data.code).toBe('30990_transfer_stopped');
  expect(await look()).toMatchObject({ can_stop: false, end: { outcome: 'stopped', error: 'transfer_stopped' } });
  expect((await stop()).data.code).toBe('30991_transfer_settled');
}
