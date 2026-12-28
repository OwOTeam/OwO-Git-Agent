import { useCallback, useEffect } from 'react';
import { api, toApiError } from '../api/client';
import type { Agent, Plan, PlanChange } from '../api/types';
import { useI18n } from '../i18n';
import { announceUsage } from '../lib/changed';
import { pending, period, reached, stopsTask, type ReachedPlan } from '../lib/reserve';
import { usePaceWords } from './pace';
import { usePlans } from './plans';
import { useAction, useShell } from './shell';

/** Acknowledging a message and letting an agent use the reserve are different decisions. */
export function useReserveChange(plan: Plan) {
  const { busy, run } = useAction();
  const { reload } = usePlans();
  return {
    busy: busy !== null,
    change: (change: PlanChange) =>
      run('reserve', () => api.put(`/plans/${plan.agent}`, change).finally(reload)),
  };
}

export function useReserveWords() {
  const { t } = useI18n();
  const { at } = usePaceWords();
  const reset = useCallback((time: string) => t('reserve.reset', { time: at(Date.parse(time) / 1000) }), [at, t]);
  const title = useCallback(({ name, stop_at_reserve, hold_connected, reserve }: ReachedPlan) => {
    const key = !stop_at_reserve ? 'reserve.warned' : hold_connected ? 'reserve.stopped' : 'reserve.tasks';
    return t(key, { name, keep: reserve.keep });
  }, [t]);
  return { title, reset };
}

export function useTaskReserve(agent?: Agent) {
  return usePlans().data?.find((plan): plan is ReachedPlan => plan.agent === agent && stopsTask(plan));
}

// The first reading can happen during the request. The reserve notice and
// the action beside the button replace a second, generic error message.
export function refreshOnReserve(error: unknown) {
  if (toApiError(error).code !== 'agent_reserve_reached') throw error;
  announceUsage();
  return null;
}

/** The owner can still ask a question. Only show the warning for their own matching account. */
export function useChatReserve(provider: string | null) {
  const { data, reload } = usePlans();
  useEffect(() => {
    if (provider === 'chatgpt') void reload();
  }, [provider, reload]);
  if (provider !== 'chatgpt') return;
  return data?.find((plan): plan is ReachedPlan => plan.with_chatgpt && reached(plan))?.reserve;
}

const TOLD = 'owo-reserve-told';

/** Once per agent and period across windows. The desks keep it until the user answers. */
export function ReserveWarnings() {
  const { data } = usePlans();
  const { notify, notices, dismiss } = useShell();
  const { title, reset } = useReserveWords();
  useEffect(() => {
    if (!data) return;
    const plans = data.filter(pending);
    for (const { reserve, id, gone } of notices) {
      if (reserve && !gone && !plans.some((plan) => plan.agent === reserve.agent && plan.reserve.resets_at === reserve.reset)) dismiss(id);
    }
    for (const plan of plans) {
      const key = `${TOLD}-${plan.agent}-${plan.reserve.minutes}`;
      if (localStorage.getItem(key) === period(plan)) continue;
      const at = plan.reserve.resets_at;
      localStorage.setItem(key, period(plan));
      notify({ tone: 'attention', title: title(plan), text: reset(at), stays: true, reserve: { agent: plan.agent, reset: at } });
    }
  }, [data, notices, notify, dismiss, title, reset]);

  return null;
}
