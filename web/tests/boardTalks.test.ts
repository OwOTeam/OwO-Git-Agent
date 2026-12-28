import { expect, test } from 'vitest';
import type { WorkActor, WorkOutcome } from '../src/api/types';
import { byAgent } from '../src/lib/actors';
import { conversationsFor } from '../src/logic/board.talks';

const actor = (id: string, outcome: WorkOutcome | null, agent = 'claude') =>
  ({ id, agent, outcome, active_at: '2026-12-28T07:00:00Z' }) as WorkActor;

test('the counts and filters cover the same conversations, across agents and without helpers or old questions', () => {
  const question: WorkOutcome = { state: 'your_turn', doing: { kind: 'asks', text: 'Which?' }, waits: true };
  const failed: WorkOutcome = { state: 'failed', doing: { kind: 'broke', what: 'Print', why: 'unknown' }, waits: false };
  const groups = byAgent([
    actor('closed', { ...question, waits: false }),
    actor('working', null),
    actor('error', failed),
    actor('ask', question, 'codex'),
    { ...actor('recent', question), active_at: '2026-12-28T08:00:00Z' },
    { ...actor('helper', failed), parent: { how: 'helper', actor: 'working' } },
  ]);
  const all = conversationsFor(groups, 'all', false);
  expect(all.waiting).toBe(2);
  expect(all.failed).toBe(1);
  expect(all.shown[0]!.talks.map(({ id }) => id)).toEqual(['recent', 'ask', 'error', 'working', 'closed']);
  const waiting = conversationsFor(groups, 'waiting', true);
  expect(waiting.shown.map(({ agent, talks }) => [agent, ...talks.map(({ id }) => id)])).toEqual([['claude', 'recent'], ['codex', 'ask']]);
  const errors = conversationsFor(groups, 'failed', true);
  expect(errors.shown).toHaveLength(1);
  expect(errors.shown[0]!.talks.map(({ id }) => id)).toEqual(['error']);
  expect(errors.waiting).toBe(2);
});
