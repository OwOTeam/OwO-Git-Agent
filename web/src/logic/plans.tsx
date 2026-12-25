import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from 'react';
import { api } from '../api/client';
import type { Agent, ConnectedTools, Plan, PlanWindow } from '../api/types';
import { useI18n } from '../i18n';
import { useUsageChanged } from '../lib/changed';
import { planKind } from '../lib/plans';
import { sameContent, useResource, type Resource } from '../lib/useResource';
import { useAction, useShell } from './shell';

const EVERY = 300_000;
const WARNED = 'owo-plan-warned';

const Context = createContext<Resource<Plan[]> | null>(null);

export function usePlans(): Resource<Plan[]> {
  const value = useContext(Context);
  if (!value) throw new Error('PlanProvider is missing');
  return value;
}

/** Watches the subscriptions of the agents, once they were used here. */
export function PlanProvider({ children }: { children: ReactNode }) {
  const plans = useResource('plans', () => api.get<Plan[]>('/plans', { refresh: false }), EVERY, sameContent);
  useUsageChanged(plans.reload);
  useWarnings(plans.data);
  const value = useMemo(() => plans, [plans.data, plans.error, plans.loading, plans.reload]);
  return <Context value={value}>{children}</Context>;
}

/** Such as "5 hours" or "week", and the model if it is only for one. */
export function useWindowName() {
  const { t } = useI18n();
  return useCallback(
    ({ minutes, scope }: PlanWindow) => {
      const hours = (minutes ?? 0) / 60;
      const days = hours / 24;
      const period =
        !minutes ? '' : days >= 28 ? t('plan.month') : days === 7 ? t('plan.week') : days >= 1 ? t('plan.days', { count: Math.round(days) }) : t('plan.hours', { count: Math.round(hours) });
      return [period, scope].filter(Boolean).join(' · ');
    },
    [t],
  );
}

/** Such as "Pro", or nothing if it is not known. */
export function useKindName() {
  const { t } = useI18n();
  return useCallback(
    (plan: Plan) => {
      const kind = planKind(plan.kind);
      return kind === 'free' ? t('plan.free') : kind;
    },
    [t],
  );
}

/** With both names if one subscription is used by both. */
export const planName = (plan: Plan) => (plan.with_chatgpt ? `${plan.name} + ChatGPT` : plan.name);

/** Once for each period, and at once when it gets worse. */
function useWarnings(plans: Plan[] | undefined) {
  const { t } = useI18n();
  const { notify, openSettings } = useShell();
  const nameOf = useWindowName();
  useEffect(() => {
    if (!plans) return;
    const before = JSON.parse(localStorage.getItem(WARNED) ?? '{}') as Record<string, string>;
    const now: Record<string, string> = {};
    for (const plan of plans) {
      for (const window of plan.watched ? plan.windows : []) {
        if (window.level === 'ok') continue;
        const key = `${plan.agent} ${window.minutes} ${window.scope ?? ''}`;
        now[key] = `${window.level} ${window.resets_at?.slice(0, 13)}`;
        if (before[key] === now[key]) continue;
        const name = [planName(plan), nameOf(window)].filter(Boolean).join(' · ');
        notify({
          tone: window.level === 'empty' ? 'problem' : 'attention',
          stays: true,
          title: t(`plan.warn_${window.level}`, { name, left: window.left }),
          action: { label: t('quota.show'), run: () => openSettings('usage') },
        });
      }
    }
    localStorage.setItem(WARNED, JSON.stringify(now));
  }, [plans, notify, openSettings, nameOf, t]);
}

/** Asks the agents now, which starts them for a moment. */
export function useRefreshPlans() {
  const { reload } = usePlans();
  const { busy, run } = useAction();
  const refresh = useCallback(
    () =>
      run('refresh', async () => {
        await api.get<Plan[]>('/plans', { refresh: true });
        await reload();
      }),
    [reload, run],
  );
  return { refresh, busy: busy !== null };
}

/** When to warn, and whether the agent has the tools of this program. */
export function usePlanForm(plan: Plan, onDone: () => void) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { reload } = usePlans();
  const { busy, run } = useAction();
  const [threshold, setThreshold] = useState(plan.watched ? plan.threshold : 0);
  return {
    threshold,
    setThreshold,
    busy: busy !== null,
    save: () =>
      run('save', async () => {
        const watched = threshold > 0;
        await api.put(`/plans/${plan.agent}`, { watched, threshold: watched ? threshold : null });
        await reload();
        notify({ tone: 'ok', title: t('quota.saved', { name: plan.name }) });
        onDone();
      }),
  };
}

export function useAgentTools(agent: Agent) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const tools = useResource('agent-tools', () => api.get<ConnectedTools[]>('/agents/tools'));
  const connected = tools.data?.find((item) => item.agent === agent)?.connected;
  return {
    connected,
    busy: busy !== null || tools.loading,
    set: (on: boolean) =>
      run('tools', async () => {
        await (on ? api.put(`/agents/${agent}/tools`, {}) : api.remove(`/agents/${agent}/tools`));
        await tools.reload();
        notify({ tone: 'ok', title: t(on ? 'plan.tools_on' : 'plan.tools_off') });
      }),
  };
}
