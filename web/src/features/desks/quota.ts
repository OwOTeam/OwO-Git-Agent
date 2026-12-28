import type { Plan, PlanWindow } from '../../api/types';

/** Both figures describe the same reading, even if the chart has older samples.
 * The reserve only applies to account-wide limits (Plan::reached). */
export function sharesOf(plan: Pick<Plan, 'keep_session' | 'keep_week'>, { left, minutes, scope }: Pick<PlanWindow, 'left' | 'minutes' | 'scope'>) {
  const keep = scope !== null ? 0 : minutes === 5 * 60 ? plan.keep_session : minutes === 7 * 24 * 60 ? plan.keep_week : 0;
  return { left, used: 100 - left, keep };
}
