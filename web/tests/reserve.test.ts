import { describe, expect, it } from 'vitest';
import type { Plan, PlanWindow, Task, TaskStep } from '../src/api/types';
import { planNews, reserveSaysIt } from '../src/lib/plans';
import { answerTo, pending, period, reached, stoppedAtReserve, stopsTask, type ReachedPlan } from '../src/lib/reserve';

const reset = '2100-01-01T04:00:00Z';
const limit = { minutes: 300, scope: null, level: 'low', resets_at: reset, pace: { mood: 'enough' } } as PlanWindow;
const plan = {
  agent: 'claude', watched: true, stop_at_reserve: true, allowed_until: null, windows: [limit],
  reserve: { minutes: 300, keep: 10, left: 9, resets_at: reset, expires_at: reset, seen: false },
} as ReachedPlan;

describe('the reserve for one subscription', () => {
  it('uses the service decision even if the remaining percentage looks low', () => {
    const unreadable: Plan = { ...plan, reserve: null };
    expect(reached(unreadable)).toBe(false);
    expect(stopsTask(unreadable)).toBe(false);
    expect(stopsTask(plan, Date.parse(reset) - 1)).toBe(true);
    expect(stopsTask(plan, Date.parse(reset))).toBe(false);
    const stale = { ...plan, reserve: { ...plan.reserve, expires_at: '2000-01-01T04:00:00Z' } };
    expect(stopsTask(stale)).toBe(false);
    expect(pending(stale)).toBe(false);
  });

  it('offers only a reminder when chosen', () => {
    const warn = { ...plan, stop_at_reserve: false };
    expect(pending(warn)).toBe(true);
    expect(stopsTask(warn)).toBe(false);
  });

  it('acknowledging a message never grants an exception', () => {
    expect(answerTo(plan, false)).toEqual({ seen_reset: reset });
    const read = { ...plan, reserve: { ...plan.reserve, seen: true } };
    expect(pending(read)).toBe(false);
    expect(stopsTask(read)).toBe(true);
    expect(answerTo(plan, true)).toEqual({ seen_reset: reset, allow_until_reset: true });
    const allowed = { ...read, allowed_until: reset };
    expect(stopsTask(allowed)).toBe(false);
    expect(stopsTask({ ...allowed, allowed_until: null })).toBe(true);
  });

  it('groups messages by agent, length and reset rather than percentage', () => {
    const key = period(plan);
    expect(period({ ...plan, reserve: { ...plan.reserve, left: 7 } })).toBe(key);
    expect(period({ ...plan, agent: 'codex' })).not.toBe(key);
    expect(period({ ...plan, reserve: { ...plan.reserve, minutes: 10080 } })).not.toBe(key);
    expect(period({ ...plan, reserve: { ...plan.reserve, resets_at: '2100-01-01T09:00:00Z' } })).not.toBe(key);
  });

  it('keeps ordinary warnings for other limits but never duplicates this one', () => {
    const scoped = { ...limit, scope: 'Opus' };
    const week = { ...limit, minutes: 10080 };
    expect(reserveSaysIt(plan, limit)).toBe(true);
    expect(reserveSaysIt(plan, scoped)).toBe(false);
    expect(reserveSaysIt(plan, week)).toBe(false);
    expect(planNews([{ ...plan, windows: [limit, scoped, week] }], {}).news.map(({ window }) => window)).toEqual([scoped, week]);
  });
});

it('a stopped task shows the reserve only for the turn that reached it', () => {
  const step: TaskStep = { kind: 'problem', code: 'agent_reserve_reached', detail: reset };
  const stopped = { state: 'stopped', steps: [step] } as Task;
  expect(stoppedAtReserve(stopped)).toBe(true);
  expect(stoppedAtReserve({ ...stopped, state: 'working' })).toBe(false);
  expect(stoppedAtReserve({ ...stopped, steps: [step, { kind: 'user', text: 'next' }] })).toBe(false);
});
