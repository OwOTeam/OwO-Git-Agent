import { expect, it } from 'vitest';
import type { GitRequest, ReadRequest } from '../src/api/requests';
import { keyOf, mayDecideRead, pending, waitingIn } from '../src/lib/agentRequests';

const read: ReadRequest = { id: 'read', project: 'p', project_name: 'shop', agents: ['a'], ends: '2026-01-01T10:00:00Z' };
const git = { id: 'git', project: 'p', round: 1, working: false, operation: 'commit' } as GitRequest;

it('names at a desk what waits in this project, also from its further folders', () => {
  const view = pending({ version: 1, reads: [read], requests: [git] });
  const names = (project: string, folders?: string[]) => waitingIn(view, project, folders).map((request) => request.id);
  expect(names('p')).toEqual(['read', 'git']);
  expect(names('q')).toEqual([]);
  expect(names('q', ['p'])).toEqual(['git']);
  // The user has agreed already.
  expect(waitingIn([{ ...git, working: true }], 'p')).toEqual([]);
  expect(view.map(keyOf)).toEqual(['read:1', 'git:1']);
});

it('keeps simultaneous conversation questions separate from code and other projects at the desk', () => {
  const first: ReadRequest = { ...read, id: 'a', level: 'first', above: false, lasting: true, talk: { agent: 'claude', id: '1', title: 'First' } };
  const second: ReadRequest = { ...first, id: 'b', talk: { agent: 'codex' as const, id: '2', title: '' } };
  const view = pending({ version: 3, reads: [first, { ...second, project: 'q' }, read, second], requests: [git] });
  const here = waitingIn(view, 'p');
  expect(here.map(keyOf)).toEqual(['a:1', 'read:1', 'b:1', 'git:1']);
  expect(here.map((request) => 'agents' in request && request.talk)).toEqual([first.talk, undefined, second.talk, false]);
});

it('another reader joins the same question without a second notification', () => {
  const shown = (one: ReadRequest) => keyOf(pending({ version: 2, reads: [one], requests: [] })[0]!);
  expect(shown(read)).toBe(shown({ ...read, agents: ['a', null] }));
  expect(shown(read)).not.toBe(shown({ ...read, id: 'another' }));
});

it('allows a project decision only when the service offers it for the conversation', () => {
  const first: ReadRequest = { ...read, level: 'first', above: true, lasting: true, talk: { agent: 'claude', id: '1', title: 'First' } };
  expect(mayDecideRead(first, 'project')).toBe(true);
  expect(mayDecideRead({ ...first, lasting: false, level: 'each' }, 'project')).toBe(false);
  expect(mayDecideRead(first, 'allow')).toBe(false);
  expect(mayDecideRead(read, 'allow')).toBe(true);
  expect(mayDecideRead(read, 'project')).toBe(false);
});

it('allows metered and unknown billing one question at a time', () => {
  const subscribed: ReadRequest = {
    ...read,
    level: 'first',
    above: false,
    lasting: true,
    talk: { agent: 'claude', id: '1', title: 'First' },
    ask: { payer: 'subscription', question: 'Where did we stop?', talk_tokens: null },
  };
  expect(mayDecideRead(subscribed, 'project')).toBe(true);
  const view = pending({ version: 1, reads: [subscribed], requests: [] });
  expect(waitingIn(view, 'p')).toMatchObject([{ ask: subscribed.ask }]);
  for (const payer of ['metered', 'unknown'] as const) {
    const request: ReadRequest = { ...subscribed, ask: { ...subscribed.ask!, payer } };
    expect(mayDecideRead(request, 'project')).toBe(false);
    expect(mayDecideRead(request, 'once')).toBe(true);
    expect(mayDecideRead(request, 'no')).toBe(true);
  }
});
