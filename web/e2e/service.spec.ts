import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { Client } from './client';
import { test } from './outside';
import { expect } from './world';

// The service is the same for both interfaces, so once is enough.
test.skip(({ ui }) => ui !== 'classic', 'does not depend on the interface');

test('a repeated request commits only once', async ({ world }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.git('add', '--all');
  const api = await Client.signIn(world);
  const id = (await api.call('post', '/projects', {}, { paths: [repo.path] })).data[0].repo.id;
  const commit = (message: string, key: string) =>
    api.call('post', '/projects/{id}/commits', { id }, { message }, { 'idempotency-key': key });
  // At the same time, as when an impatient connection asks again.
  const [first, second] = await Promise.all([commit('feat: once', 'key-00001'), commit('feat: once', 'key-00001')]);
  expect(first.data.id).toBe(second.data.id);
  expect(repo.git('rev-list', '--count', 'HEAD')).toBe('1');
  // A refusal is repeated as well, and a key cannot be used for anything else.
  expect((await commit('feat: again', 'key-00002')).data.code).toBe('30111_git_nothing_to_commit');
  expect((await commit('feat: other', 'key-00001')).data.code).toBe('20003_key_reused');
});

test('an error can be found in the log, and the log keeps secrets', async ({ world }) => {
  const repo = world.repo('shop');
  const api = await Client.signIn(world);
  const id = (await api.call('post', '/projects', {}, { paths: [repo.path] })).data[0].repo.id;
  await api.call('put', '/providers/{id}', { id: 'openai' }, { base_url: '', model: '', key: 'sk-never-log-this' });
  const failed = await api.call(
    'post',
    '/projects/{id}/commits',
    { id },
    { message: 'a private message' },
    { 'x-request-id': 'my-request-1' },
  );
  expect(failed.status).toBe(409);
  expect(failed.data.trace_id).toBe('my-request-1');
  expect(failed.headers.get('x-request-id')).toBe('my-request-1');
  const folder = join(world.folder, 'home/logs');
  const read = () =>
    readdirSync(folder)
      .map((name) => readFileSync(join(folder, name), 'utf8'))
      .join('');
  await expect.poll(read).toContain('my-request-1');
  const lines = read()
    .trim()
    .split('\n')
    .map((line) => JSON.parse(line));
  expect(lines.find((line) => line.message === 'ready')).toMatchObject({ level: 'INFO', port: expect.any(Number) });
  expect(lines.find((line) => line.code === 'git_nothing_to_commit')).toBeDefined();
  expect(read()).not.toMatch(/never-log-this|private message/);
});
