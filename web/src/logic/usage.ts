import { useState } from 'react';
import { api } from '../api/client';
import type { ModelUsage, Project, Provider, Usage, UsageDay } from '../api/types';
import { useI18n } from '../i18n';
import { daysShown, today, type Measure } from '../lib/calendar';
import { useResource } from '../lib/useResource';
import { perMillion, priceOf, type Period } from '../lib/usage';
import { nameIn } from './providers';
import { useAction, useShell } from './shell';

/** What the models used and cost: a year at a glance, the last days added up, or one day. */
export function useUsage() {
  const { t } = useI18n();
  const [period, setPeriod] = useState<Period>(30);
  const [measure, setMeasure] = useState<Measure | null>(null);
  const [editing, edit] = useState<ModelUsage | null>(null);
  const [day, choose] = useState<string | null>(null);
  const offset = -new Date().getTimezoneOffset();
  /** Either the models that are asked here, or the agents, which have accounts of their own. */
  const [agents, setAgents] = useState(false);
  const load = (days: number) => api.get<Usage>('/usage', { days, offset, agents });
  const usage = useResource(`usage:${period}:${agents}`, () => load(period), 60_000);
  const year = useResource(`usage:year:${agents}`, () => load(daysShown(today(offset))), 60_000);
  const loadDay = () => api.get<UsageDay>('/usage/day', { day: day!, offset, agents });
  const detail = useResource(day && `usage:${day}:${agents}`, loadDay, 60_000);
  const providers = useResource('providers', () => api.get<Provider[]>('/providers'));
  // For the logo beside each project in the breakdown; the usage itself only has its id and name.
  const projects = useResource('usage-projects', () => api.get<{ projects: Project[] }>('/projects'));
  const priced = Boolean(year.data?.total.cost);
  return {
    period,
    setPeriod,
    agents,
    setAgents,
    usage,
    year,
    /** The day that is looked at, instead of the period. */
    day,
    choose,
    detail,
    /** Models on this computer and subscriptions cost nothing, so there is only their work to show. */
    canMeasure: !agents || priced,
    measure: agents && !priced ? ('tokens' as const) : (measure ?? (priced && !agents ? 'cost' : 'tokens')),
    /** A model on this computer was used in the last year. */
    knowsLocal: Boolean(year.data?.models.some(({ local }) => local)),
    setMeasure,
    editing,
    edit,
    /** It also counts for earlier requests whose cost was not known. */
    priceSaved: () => {
      edit(null);
      void Promise.all([usage.reload(), year.reload(), day && detail.reload()]);
    },
    nameOf: (id: string) => {
      const provider = providers.data?.find((item) => item.id === id);
      return ({ 'claude-code': 'Claude Code', codex: 'Codex' })[id] ?? (provider ? nameIn(provider, t) : id);
    },
    projects: projects.data?.projects ?? [],
  };
}

export type UsageState = ReturnType<typeof useUsage>;

/** A price of one's own, for models whose price is not known or different. */
export function usePriceForm(item: ModelUsage, onDone: () => void) {
  const { t, language } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const typed = (price?: number) =>
    price === undefined ? '' : new Intl.NumberFormat(language, { maximumFractionDigits: 3 }).format(perMillion(price));
  const [input, setInput] = useState(typed(item.price?.input));
  const [cached, setCached] = useState(typed(item.price?.cached));
  const [output, setOutput] = useState(typed(item.price?.output));
  const price = priceOf(input, cached, output);
  const store = (next: typeof price) =>
    run('price', async () => {
      await api.put('/usage/price', { provider: item.provider, model: item.model, price: next });
      notify({ tone: 'ok', title: t(next ? 'usage.price_saved' : 'usage.price_reset_done', { model: item.model }) });
      onDone();
    });
  return {
    fields: [
      { name: 'input', value: input, set: setInput },
      { name: 'cached', value: cached, set: setCached },
      { name: 'output', value: output, set: setOutput },
    ] as const,
    valid: price !== null,
    busy: busy !== null,
    save: () => price && store(price),
    reset: () => store(null),
  };
}
