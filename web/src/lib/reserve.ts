import type { Plan, PlanChange, Reserve, Task } from '../api/types';

export type ReachedPlan = Plan & { reserve: Reserve };

/** The service decides if a reading counts. A reset can pass between updates. */
export function reached(plan: Plan, now = Date.now()): plan is ReachedPlan {
  if (!plan.reserve || (plan.allowed_until && Date.parse(plan.allowed_until) > now)) return false;
  return Date.parse(plan.reserve.resets_at) > now && Date.parse(plan.reserve.expires_at) > now;
}

/** Reading the notice doesn't let tasks spend what the user kept. */
export function stopsTask(plan: Plan, now = Date.now()): plan is ReachedPlan {
  return plan.stop_at_reserve && reached(plan, now);
}

export const pending = (plan: Plan): plan is ReachedPlan => reached(plan) && !plan.reserve.seen;

export const period = (plan: ReachedPlan) => `${plan.agent} ${plan.reserve.minutes} ${plan.reserve.resets_at}`;

export function answerTo(plan: ReachedPlan, allow: boolean): PlanChange {
  const seen_reset = plan.reserve.resets_at;
  return allow ? { seen_reset, allow_until_reset: true } : { seen_reset };
}

/** A past stop stays in the history when a task goes on. */
export function stoppedAtReserve(task: Task) {
  const last = task.steps.at(-1);
  return task.state === 'stopped' && last?.kind === 'problem' && last.code === 'agent_reserve_reached';
}
