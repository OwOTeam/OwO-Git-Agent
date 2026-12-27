import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from 'react';
import { api } from '../api/client';
import type { Quota, QuotaChange } from '../api/types';
import { useI18n } from '../i18n';
import { useUsageChanged } from '../lib/changed';
import { inUnits, readUnits, remainder } from '../lib/quota';
import { sameContent, useResource, type Resource } from '../lib/useResource';
import { useKeyName } from './keys';
import { useAction, useShell } from './shell';

const EVERY = 300_000;
const WARNED = 'owo-quota-warned';

const Context = createContext<Resource<Quota[]> | null>(null);

/** The same answer for every place that shows it. */
export function useQuotas(): Resource<Quota[]> {
  const value = useContext(Context);
  if (!value) throw new Error('QuotaProvider is missing');
  return value;
}

/** Watches the credit in the background and speaks up before it is gone. */
export function QuotaProvider({ children }: { children: ReactNode }) {
  const quotas = useResource('quotas', () => api.get<Quota[]>('/quotas', { refresh: false }), EVERY, sameContent);
  useUsageChanged(quotas.reload);
  useWarnings(quotas.data);
  const value = useMemo(() => quotas, [quotas.data, quotas.error, quotas.loading, quotas.reload]);
  return <Context value={value}>{children}</Context>;
}

/** `DeepSeek`, or `DeepSeek · Work` where there are several keys. */
type Purse = Pick<Quota, 'provider' | 'name' | 'key' | 'alias'>;

export function useQuotaName() {
  const purseName = usePurseName();
  return useCallback(
    (quotas: Purse[], purse: Purse) => (keysOf(quotas, purse).length > 1 ? `${purse.name} · ${purseName(quotas, purse)}` : purse.name),
    [purseName],
  );
}

/** Only the key: `Work`, where the provider stands above it. */
export function usePurseName() {
  const keyName = useKeyName();
  return useCallback((quotas: Purse[], purse: Purse) => keyName(keysOf(quotas, purse), purse.key), [keyName]);
}

const keysOf = (quotas: Purse[], { provider }: Purse) =>
  quotas
    .filter((other) => other.provider === provider)
    .map((other) => ({ id: other.key, alias: other.alias }))
    .filter((other, at, all) => all.findIndex((same) => same.id === other.id) === at);

/** Once a day for each key and currency, and at once when it gets worse. */
function useWarnings(quotas: Quota[] | undefined) {
  const { t, money } = useI18n();
  const { notify, openSettings } = useShell();
  const nameOf = useQuotaName();
  useEffect(() => {
    if (!quotas) return;
    const before = JSON.parse(localStorage.getItem(WARNED) ?? '{}') as Record<string, string>;
    const now: Record<string, string> = {};
    for (const quota of quotas) {
      const { provider, key, level, watched, left, currency } = quota;
      if (!watched || (level !== 'low' && level !== 'empty')) continue;
      const purse = [provider, key, currency].join(' ');
      now[purse] = `${level} ${new Date().toDateString()}`;
      if (before[purse] === now[purse]) continue;
      const name = nameOf(quotas, quota);
      notify({
        tone: level === 'empty' ? 'problem' : 'attention',
        stays: true,
        title: t(`quota.warn_${level}`, { name, left: money(Math.max(left ?? 0, 0), currency) }),
        action: { label: t('quota.show'), run: () => openSettings('usage') },
      });
    }
    localStorage.setItem(WARNED, JSON.stringify(now));
  }, [quotas, notify, openSettings, t, money, nameOf]);
}

/** The credit of the key in use, if there is little left in every currency. */
export function useLowQuota(provider: string | null | undefined): Quota | undefined {
  const { data } = useQuotas();
  const own = data?.filter((item) => item.provider === provider && item.used && item.watched && item.level);
  return own?.some((item) => item.level === 'ok') ? undefined : (own?.find((item) => item.level === 'low') ?? own?.[0]);
}

/** Asks the providers again right now. */
export function useRefreshQuotas() {
  const { reload } = useQuotas();
  const { busy, run } = useAction();
  const refresh = useCallback(
    () =>
      run('refresh', async () => {
        await api.get<Quota[]>('/quotas', { refresh: true });
        await reload();
      }),
    [reload, run],
  );
  return { refresh, busy: busy !== null };
}

/** What counts as full and as low. Empty fields mean the usual values. */
export function useQuotaForm(quota: Quota, onDone: () => void) {
  const { t, language } = useI18n();
  const { notify } = useShell();
  const { reload } = useQuotas();
  const { busy, run } = useAction();
  const typed = (amount: number | null) => (amount === null ? '' : inUnits(amount, language));
  const [start, setStart] = useState(typed(quota.own_start ? quota.start : null));
  const [threshold, setThreshold] = useState(typed(quota.own_threshold ? quota.threshold : null));
  const [watched, setWatched] = useState(quota.watched);
  const [first, second] = [readUnits(start), readUnits(threshold)];
  const valid = first !== undefined && second !== undefined && (quota.reported || !watched || first !== null);
  const store = (restart: boolean) =>
    run(restart ? 'restart' : 'save', async () => {
      const { key, currency } = quota;
      const change: QuotaChange = { key, currency, watched, start: first ?? null, threshold: second ?? null, restart };
      await api.put(`/providers/${quota.provider}/quota`, change);
      await reload();
      notify({ tone: 'ok', title: t('quota.saved', { name: quota.name }) });
      onDone();
    });
  // What an empty field will mean.
  const usual = first ?? quota.start;
  return {
    start,
    setStart,
    threshold,
    setThreshold,
    watched,
    setWatched,
    valid,
    busy,
    usualStart: quota.own_start ? '' : typed(quota.start),
    usualThreshold: usual === null || usual === undefined ? '' : inUnits(remainder(usual), language),
    save: () => valid && store(false),
    restart: () => valid && store(true),
  };
}
