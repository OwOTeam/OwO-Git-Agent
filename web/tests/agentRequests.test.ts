import { expect, it } from 'vitest';
import type { GitRequest, ReadRequest } from '../src/api/requests';
import { keyOf, pending, readingIn } from '../src/lib/agentRequests';

const read: ReadRequest = { id: 'read', project: 'p', project_name: 'shop', agents: ['a'], ends: '2026-01-01T10:00:00Z' };
const git = { id: 'git', project: 'p', round: 1, working: false } as GitRequest;

it('shows only its own live question at a desk, independently of a Git request', () => {
  const view = pending({ version: 1, reads: [read], requests: [git] });
  expect(readingIn(view, 'p')).toMatchObject({ ...read, working: false });
  expect(readingIn(view, 'q')).toBeUndefined();
  expect(readingIn([git], 'p')).toBeUndefined();
  expect(view.map(keyOf)).toEqual(['read:1', 'git:1']);
});

it('another reader joins the same question without a second notification', () => {
  const shown = (one: ReadRequest) => keyOf(pending({ version: 2, reads: [one], requests: [] })[0]!);
  expect(shown(read)).toBe(shown({ ...read, agents: ['a', null] }));
  expect(shown(read)).not.toBe(shown({ ...read, id: 'another' }));
});
