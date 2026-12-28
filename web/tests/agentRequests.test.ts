import { expect, it } from 'vitest';
import type { GitRequest, ReadRequest } from '../src/api/requests';
import { keyOf, pending, readingIn } from '../src/lib/agentRequests';

const read: ReadRequest = { id: 'read', project: 'p', project_name: 'shop', agents: ['a'], ends: '2026-01-01T10:00:00Z' };
const git = { id: 'git', project: 'p', round: 1, working: false } as GitRequest;

it('shows only its own live question at a desk, independently of a Git request', () => {
  const view = pending({ version: 1, reads: [read], requests: [git] });
  expect(readingIn(view, 'p')).toMatchObject([{ ...read, working: false }]);
  expect(readingIn(view, 'q')).toEqual([]);
  expect(readingIn([git], 'p')).toEqual([]);
  expect(view.map(keyOf)).toEqual(['read:1', 'git:1']);
});

it('keeps simultaneous conversation questions separate from code and other projects at the desk', () => {
  const first: ReadRequest = { ...read, id: 'a', talk: { agent: 'claude', id: '1', title: 'First' } };
  const second: ReadRequest = { ...read, id: 'b', talk: { agent: 'codex', id: '2', title: '' } };
  const view = pending({ version: 3, reads: [first, { ...second, project: 'q' }, read, second], requests: [git] });
  const here = readingIn(view, 'p');
  expect(here.map(keyOf)).toEqual(['a:1', 'read:1', 'b:1']);
  expect(here.map((request) => request.talk)).toEqual([first.talk, undefined, second.talk]);
});

it('another reader joins the same question without a second notification', () => {
  const shown = (one: ReadRequest) => keyOf(pending({ version: 2, reads: [one], requests: [] })[0]!);
  expect(shown(read)).toBe(shown({ ...read, agents: ['a', null] }));
  expect(shown(read)).not.toBe(shown({ ...read, id: 'another' }));
});
