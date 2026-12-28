import type { DiscardRequest } from '../src/api/discard';
import { rehearsed, type Plan, type StepRequest } from '../src/api/forecast';
import type { On } from './api-parts';
import { expect, type Model, type Repo } from './world';

/** A check does not restore anything. Applying checks again before restoring either file. */
export async function useDiscard(on: On, repo: Repo) {
  const files = { tracked: ['greeting.txt'], untracked: ['new.txt'] };
  const discard = async (request: DiscardRequest) => (await on('post', '/discard', {}, request)).data;
  const before = repo.read('greeting.txt');
  const draft = repo.read('new.txt');
  const saved = await discard({ ...files, with_undo: true });
  expect(saved).toMatchObject({ backup: expect.any(String), trash: expect.any(Number), moved_to: expect.any(String), submodules: [] });
  const undo = { backup: saved.backup, trash: saved.trash };
  expect(await discard({ ...files, undo })).toEqual({ blocked: [] });
  expect(repo.git('status', '--porcelain', '--', 'greeting.txt', 'new.txt')).toBe('');
  const apply = { ...files, undo: { ...undo, apply: true } };
  repo.write('new.txt', 'later\n');
  expect(await discard(apply)).toEqual({ blocked: ['new.txt'] });
  expect(repo.read('greeting.txt')).not.toBe(before);
  expect(repo.read('new.txt')).toBe('later\n');
  await discard({ tracked: [], untracked: ['new.txt'] });
  expect(await discard(apply)).toEqual({ blocked: [] });
  expect(repo.read('greeting.txt')).toBe(before);
  expect(repo.read('new.txt')).toBe(draft);
  expect(await discard(files)).toEqual({ moved_to: expect.any(String), submodules: [] });
}

/** A resolution edited after staging needs another preview with the user's decision. */
export async function useMerge(on: On, repo: Repo, model: Model) {
  await on('post', '/integrate', {}, { source: 'main', strategy: 'merge' });
  await on('get', '/conflicts');
  const file = await on('get', '/conflicts/file', { path: 'greeting.txt' });
  model.reply = JSON.stringify({ summary: 's', checks: [], conflicts: [{ number: 1, choice: 'both', content: '', reason: 'r', confidence: 'high' }] });
  await on('post', '/assist/conflict', {}, { path: 'greeting.txt', language: 'en' });
  model.reply = 'ok';
  await on('post', '/conflicts/resolve', {}, { path: 'greeting.txt', resolution: { texts: { 0: 'both\n' }, version: file.data.version } });
  await on('post', '/conflicts/reopen', {}, { path: 'greeting.txt' });
  await on('post', '/conflicts/resolve', {}, { path: 'greeting.txt', whole: 'ours' });
  const status = (await on('get', '/status')).data;
  expect(status).toMatchObject({ operation: { kind: 'merge' }, merge_title: expect.stringMatching(/^Merge /) });
  repo.write('greeting.txt', 'title\ncombined\nend\n');
  const look = async (plan: Plan) => (await on('post', '/forecast', {}, plan)).data;
  const step = { step: 'continue', message: 'merge: combined' } as const;
  const first = await look({ does: 'step', ...step, decision: null });
  expect(first).toMatchObject({ rehearsal: null, pending: { paths: ['greeting.txt'], version: expect.any(String) } });
  const decision = { pending: first.pending, stage: true };
  const final = await look({ does: 'step', ...step, decision });
  expect(final.pending).toEqual(first.pending);
  const request: StepRequest = { ...step, decision, accepted: [] };
  const finish = async () => (await on('post', '/operation', {}, request, rehearsed(final.seen))).data;
  repo.write('greeting.txt', 'title\nedited again\nend\n');
  expect((await finish()).code).toMatch(/_git_state_changed$/);
  repo.write('greeting.txt', 'title\ncombined\nend\n');
  expect((await finish()).result).toBe('done');
  expect(repo.git('log', '-1', '--format=%s')).toBe(step.message);
  expect(repo.git('show', 'HEAD:greeting.txt')).toBe('title\ncombined\nend');
  expect((await on('get', '/status')).data).not.toHaveProperty('merge_title');
}
