import { useEffect, useState } from 'react';
import { api } from '../api/client';
import type { Provider, Settings } from '../api/types';
import { useI18n } from '../i18n';
import { announceModels, announceUsage } from '../lib/changed';
import { desktop } from '../lib/desktop';
import { useResource } from '../lib/useResource';
import { isGateway, withNames } from './providers';
import { useHeldNow } from './requests';
import { useAction, useShell } from './shell';

export function useProviders() {
  const { t } = useI18n();
  const { settings } = useShell();
  const providers = useResource('providers', () => api.get<Provider[]>('/providers'));
  const [chosen, choose] = useState<string | null>(null);
  const id = chosen ?? settings.default_provider ?? 'anthropic';
  const all = withNames(providers.data ?? [], t);
  return {
    all,
    providers,
    provider: all.find((item) => item.id === id) ?? all[0],
    choose,
    main: all.filter((item) => item.primary),
    other: all.filter((item) => !item.primary),
    isUsed: (provider: Provider) => provider.id === settings.default_provider,
  };
}

/** One that is only unread is not missing: whoever types it again would replace it for nothing. */
export function missingProviderKey(provider: Pick<Provider, 'needs_key' | 'plan' | 'key_place' | 'key_unread'>, typed: string) {
  return provider.needs_key && !provider.plan && !provider.key_place && !provider.key_unread && !typed.trim();
}

/** Address, model and key of one provider. */
export function useProviderForm(provider: Provider, onSaved: () => Promise<void>) {
  const { t } = useI18n();
  const { settings, saveSettings, notify } = useShell();
  const { busy, run } = useAction();
  const [name, setName] = useState(provider.named ? provider.name : '');
  const [url, setUrl] = useState(provider.current_url);
  const [model, setModel] = useState(provider.current_model);
  const [key, setKey] = useState('');
  const [models, setModels] = useState<string[]>([]);
  const inUse = settings.default_provider === provider.id;
  /** What it is called as soon as it is saved. */
  const called = isGateway(provider) ? name.trim() || t('models.gateway') : provider.name;
  useEffect(() => setModel(provider.current_model), [provider.current_model]);

  const missingKey = missingProviderKey(provider, key);
  const path = `/providers/${provider.id}`;
  const store = async () => {
    await api.put(path, { base_url: url, model, key: key.trim() || null, ...(isGateway(provider) && { name }) });
    announceModels();
    setKey('');
    await onSaved();
  };
  return {
    switchTo: (next: Provider) => {
      setName(next.named ? next.name : '');
      setUrl(next.current_url);
      setModel(next.current_model);
      setModels([]);
      setKey('');
    },
    isGateway: isGateway(provider),
    name,
    setName,
    url,
    setUrl,
    model,
    setModel,
    key,
    setKey,
    models,
    inUse,
    busy,
    missingKey,
    save: () => !missingKey && !busy &&
      run('save', async () => {
        await store();
        if (!inUse) {
          if (!await saveSettings({ default_provider: provider.id })) return;
          // saveSettings reports errors and rolls back the optimistic choice.
          if ((await api.get<Settings>('/settings')).default_provider !== provider.id) return;
        }
        notify({ tone: 'ok', title: t('models.saved', { provider: called }) });
      }),
    loadModels: () => !missingKey && !busy &&
      run('models', async () => {
        await store();
        const names = await api.get<string[]>(`${path}/models`);
        announceModels();
        setModels(names);
        if (!model && names[0]) setModel(names[0]);
      }),
    test: () => !missingKey && !busy &&
      run('test', async () => {
        await store();
        const { answer } = await api.post<{ answer: string }>(`${path}/test`).finally(announceUsage);
        notify({ tone: 'ok', title: t('models.works', { provider: called, answer: answer.slice(0, 80) }) });
      }),
    /** With a stored key, there is a list instead of one field. */
    hasKeys: provider.keys.some((key) => key.place !== 'environment'),
    keyHint: provider.key_unread
      ? undefined
      : provider.key_place
        ? t('models.key_from', { variable: provider.variable ?? '' })
        : t(provider.needs_key ? 'models.need_key' : 'models.key_optional'),
  };
}

/** Whether the service ends with the window. A browser cannot do that. */
export const SERVICE_HINT = desktop ? 'desktop.service_hint' : 'settings.quit_hint';

/** Stops the background service after a question. */
export function useQuit() {
  const { t, number } = useI18n();
  const heldNow = useHeldNow();
  const { confirm } = useShell();
  const { run } = useAction();
  return async () => {
    const held = await heldNow();
    const agreed = await confirm({
      title: t('settings.quit'),
      lines: [t('settings.quit_text'), ...(held ? [t('settings.quit_held', { count: held, number: number(held) })] : [])],
      confirm: t('settings.quit'),
      danger: true,
    });
    if (agreed) await run('quit', () => api.post('/quit'));
  };
}
