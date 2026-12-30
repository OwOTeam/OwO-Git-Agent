import type { BatchInput, BatchStart } from '../src/api/batches';
import type { On } from './api-parts';
import { expect } from './world';

/** Several pieces of work at once. Agents are allowed in the project already. */
export async function useBatches(on: On) {
  const item = (id: number, title: string, after: number[]) => ({
    id, title, after, what: '', done_when: '', files: ['made.txt'], difficulty: 'easy' as const,
    who: { agent: 'codex' as const, route: null, model: null }, why: '', check: null, chosen: true,
  });
  const input: BatchInput = {
    title: '', request: 'both', permission: 'auto', push: false, at_once: 1,
    items: [item(1, 'wait for me', []), item(2, 'wait too', [])],
  };
  const made = (await on('post', '/batches', {}, input)).data;
  expect(made).toMatchObject({ title: 'wait for me', phase: 'new', version: 1, behind: [{ item: 2, after: 1, path: 'made.txt' }] });
  const batch = made.id as string;
  const round = { ...input, items: [item(1, 'a', [2]), item(2, 'b', [1])] };
  expect((await on('put', '/batches/{batch}', { batch }, { version: 1, batch: round })).data).toMatchObject({ code: '30315_batch_circle' });
  await on('put', '/batches/{batch}', { batch }, { version: 1, batch: { ...input, title: 'Two' } });
  const start = (version: number): BatchStart => ({ version, item: null, seen: [] });
  expect((await on('post', '/batches/{batch}/start', { batch }, start(1))).data).toMatchObject({ code: '30207_file_changed' });
  expect((await on('post', '/batches/{batch}/start', { batch }, start(2))).data).toMatchObject({ title: 'Two', phase: 'going' });
  const until = async (state: string) => {
    for (;;) {
      const now = (await on('get', '/batches')).data[0];
      if (now.items[0].task?.state === state) return now;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
  };
  expect((await until('working')).items[1].standing).toEqual({ state: 'waits', on: [1] });
  await on('post', '/batches/{batch}/stop', { batch });
  const stopped = await until('stopped');
  expect(stopped.items.map((one: { standing: object }) => one.standing)).toEqual([
    { state: 'held', why: { reason: 'own', how: 'stopped' } },
    { state: 'held', why: { reason: 'stopped' } },
  ]);
  await on('delete', '/batches/{batch}', { batch, version: '2' });
  const task = stopped.items[0].task.id as string;
  await on('post', '/tasks/{task}/discard', { task }, { repositories: [], submodules: [] });
  await on('delete', '/tasks/{task}', { task });
}
