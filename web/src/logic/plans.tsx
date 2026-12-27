import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from 'react';
import { api } from '../api/client';
import type { Agent, AgentModel, Plan, PlanChange, PlanWindow, Program } from '../api/types';
import { useI18n } from '../i18n';
import { lacksName, withModel } from '../lib/agentModels';
import { useUsageChanged } from '../lib/changed';
import { minorUnits, planKind, planNews } from '../lib/plans';
import { sameContent, useResource, type Resource } from '../lib/useResource';
import { useAction, useShell } from './shell';

const EVERY = 300_000;
const TIER_WAIT = 22_000;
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
  const agyRead = plans.data?.find((plan) => plan.agent === 'antigravity' && plan.signed_in)?.checked_at;
  const { reload } = plans;
  useEffect(() => {
    if (!agyRead) return;
    // The tier is read in the background. This request reuses the fresh quota.
    const remaining = Date.parse(agyRead) + TIER_WAIT - Date.now();
    if (remaining <= 0 || remaining > TIER_WAIT) return;
    const timer = window.setTimeout(() => void reload(), remaining);
    return () => clearTimeout(timer);
  }, [agyRead, reload]);
  useUsageChanged(plans.reload);
  useWarnings(plans.data);
  const value = useMemo(() => plans, [plans.data, plans.error, plans.loading, plans.reload]);
  return <Context value={value}>{children}</Context>;
}

/** Only Claude Code and Codex take tasks and have model/effort settings. */
export const isTaskAgent = (program: Program): program is Agent => program === 'claude' || program === 'codex';

/** Such as "5 hours" or "Week", without any group or model name. */
export function usePeriodName() {
  const { t } = useI18n();
  return useCallback(
    ({ minutes }: PlanWindow) => {
      const hours = (minutes ?? 0) / 60;
      const days = hours / 24;
      return !minutes ? '' : days >= 28 ? t('plan.month') : days === 7 ? t('plan.week') : days >= 1 ? t('plan.days', { count: Math.round(days) }) : t('plan.hours', { count: Math.round(hours) });
    },
    [t],
  );
}

/** Such as "5 hours" or "week", and the model or group if it is only for one. */
export function useWindowName() {
  const periodOf = usePeriodName();
  return useCallback((window: PlanWindow) => [periodOf(window), window.scope].filter(Boolean).join(' · '), [periodOf]);
}

/** Groups windows by scope when a plan tracks more than one named group. */
export function windowGroups(windows: PlanWindow[]): { scope: string; windows: PlanWindow[] }[] | null {
  const scopes = [...new Set(windows.map((window) => window.scope))];
  if (windows.length <= 2 || scopes.length <= 1 || !scopes.every((scope): scope is string => Boolean(scope))) return null;
  return scopes.map((scope) => ({
    scope,
    windows: windows.filter((window) => window.scope === scope).sort((a, b) => (a.minutes ?? Infinity) - (b.minutes ?? Infinity)),
  }));
}

/** What is left of a subscription in few words: one line, or one for each group of models. */
export function usePlanLines() {
  const { t } = useI18n();
  const nameOf = useWindowName();
  const periodOf = usePeriodName();
  return ({ windows }: Plan) => {
    const list = (of: PlanWindow[], name: (window: PlanWindow) => string) => of.map((window) => t('plan.left_in', { name: name(window), left: window.left }));
    const groups = windowGroups(windows);
    if (groups) return groups.map(({ scope, windows: own }) => [scope, ...list(own, periodOf)].join(' · '));
    return windows.length ? [list(windows, nameOf).join(' · ')] : [];
  };
}

/** Such as "Pro", or nothing if it is not known. */
export function useKindName() {
  const { t } = useI18n();
  return useCallback(
    (plan: Plan) => {
      const kind = planKind(plan.kind, plan.agent);
      return kind === 'free' && plan.agent !== 'antigravity' ? t('plan.free') : kind;
    },
    [t],
  );
}

/** What is left of the credits beside a subscription, or what was spent, or that nobody says so. */
export function useCreditsText() {
  const { t, money, number } = useI18n();
  return useCallback(
    ({ credits }: Plan) => {
      if (!credits) return null;
      if (credits.unlimited) return t('plan.credits_unlimited');
      if (credits.left !== null) {
        const left = Number(credits.left);
        return t('plan.credits_left', { number: Number.isFinite(left) ? number(left) : credits.left });
      }
      const { spent, cap, currency } = credits;
      if (spent === null || !currency) return t('plan.credits_some');
      const text = (amount: number | null) => {
        const value = amount === null ? null : minorUnits(amount, currency);
        return value === null ? null : money(value * 1e9, currency);
      };
      const [used, most] = [text(spent), text(cap)];
      if (!used) return t('plan.credits_some');
      return most ? t('plan.credits_spent_of', { spent: used, cap: most }) : t('plan.credits_spent', { spent: used });
    },
    [t, money, number],
  );
}

/** What comes when a limit is used up. Nothing if nobody knows. */
export function useWhatThen() {
  const { t, dateTime } = useI18n();
  return useCallback(
    (plan: Plan, { level, resets_at }: PlanWindow) => {
      if (level === 'ok') return null;
      if (plan.credits) return t(level === 'empty' ? 'plan.on_credits' : 'plan.then_credits');
      return resets_at && t('plan.then_wait', { time: dateTime(resets_at) });
    },
    [t, dateTime],
  );
}

/** With both names if one subscription is used by both. */
export const planName = (plan: Plan) => (plan.with_chatgpt ? `${plan.name} + ChatGPT` : plan.name);

/** Says once for each period what `planNews` finds. */
function useWarnings(plans: Plan[] | undefined) {
  const { t } = useI18n();
  const { notify, openSettings } = useShell();
  const nameOf = useWindowName();
  const whatThen = useWhatThen();
  useEffect(() => {
    if (!plans) return;
    const before = JSON.parse(localStorage.getItem(WARNED) ?? '{}') as Record<string, string>;
    const { now, news } = planNews(plans, before);
    for (const { plan, window } of news) {
      const name = [planName(plan), nameOf(window)].filter(Boolean).join(' · ');
      notify({
        tone: window.level === 'empty' ? 'problem' : 'attention',
        stays: true,
        title: [t(`plan.warn_${window.level}`, { name, left: window.left }), whatThen(plan, window)].filter(Boolean).join(' · '),
        action: { label: t('quota.show'), run: () => openSettings('usage') },
      });
    }
    localStorage.setItem(WARNED, JSON.stringify(now));
  }, [plans, notify, openSettings, nameOf, whatThen, t]);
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

/** Whole percent from 0 to 90, or null if the text is not valid. */
export function parseKeep(text: string): number | null {
  const trimmed = text.trim();
  if (!/^\d+$/.test(trimmed)) return null;
  const value = Number(trimmed);
  return value >= 0 && value <= 90 ? value : null;
}

/** When to warn, what to keep back for the user, and the model for its tasks. */
export function usePlanForm(plan: Plan, onDone: () => void) {
  const { t } = useI18n();
  const { notify, settings, saveSettings } = useShell();
  const { reload } = usePlans();
  const { busy, run } = useAction();
  const agent = plan.agent;
  const taskAgent = isTaskAgent(agent);
  const initialThreshold = plan.watched ? plan.threshold : 0;
  const [threshold, setThreshold] = useState(initialThreshold);
  const [keepSession, setKeepSession] = useState(String(plan.keep_session));
  const [keepWeek, setKeepWeek] = useState(String(plan.keep_week));
  const [model, setModel] = useState<AgentModel | null>(taskAgent ? (settings.agent_models?.[agent] ?? null) : null);
  const sessionValue = parseKeep(keepSession);
  const weekValue = parseKeep(keepWeek);
  const keepSessionBad = sessionValue === null;
  const keepWeekBad = weekValue === null;
  return {
    threshold,
    setThreshold,
    keepSession,
    setKeepSession,
    keepSessionBad,
    keepWeek,
    setKeepWeek,
    keepWeekBad,
    model,
    setModel,
    busy: busy !== null,
    save: () =>
      run('save', async () => {
        if ((taskAgent && lacksName(model)) || sessionValue === null || weekValue === null) return;
        if (isTaskAgent(agent)) {
          const before = settings.agent_models?.[agent] ?? null;
          if (!sameContent(model, before)) await saveSettings((now) => ({ agent_models: withModel(now.agent_models, agent, model) }));
        }
        const change: PlanChange = {};
        if (threshold !== initialThreshold) {
          const watched = threshold > 0;
          change.watched = watched;
          change.threshold = watched ? threshold : null;
        }
        if (sessionValue !== plan.keep_session) change.keep_session = sessionValue;
        if (weekValue !== plan.keep_week) change.keep_week = weekValue;
        if (Object.keys(change).length > 0) await api.put(`/plans/${plan.agent}`, change);
        await reload();
        notify({ tone: 'ok', title: t('quota.saved', { name: plan.name }) });
        onDone();
      }),
  };
}
