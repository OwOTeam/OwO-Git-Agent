import type { On } from './api-parts';
import type { Client } from './client';
import { expect } from './world';

export async function useTerminal(api: Client, on: On) {
  const shells = (await api.call('get', '/terminal-shells')).data;
  expect(shells.preferred).toBeNull();
  const changed = await api.call('put', '/terminal-shells', {}, { shell: null });
  expect(changed.data.preferred).toBeNull();
  for (const shell of [Number.MAX_SAFE_INTEGER, '/bin/sh']) {
    const refused = await on('post', '/terminals', {}, { columns: 80, rows: 24, shell });
    expect(refused.status).toBe(400);
  }
  expect((await on('get', '/terminals')).data).toEqual([]);

  const opened = await on('post', '/terminals', {}, { columns: 80, rows: 24 });
  expect(opened.data).toMatchObject({ shell: shells.system, fallback: false });
  const terminal = opened.data.id;
  expect((await on('get', '/terminals')).data).toEqual([opened.data]);
  await on('post', '/terminals/{terminal}/size', { terminal }, { columns: 100, rows: 30 });
  await on('post', '/terminals/{terminal}/input', { terminal }, { text: 'exit\n' });
  await on('get', '/terminals/{terminal}/output', { terminal });
  await on('delete', '/terminals/{terminal}', { terminal });
}
