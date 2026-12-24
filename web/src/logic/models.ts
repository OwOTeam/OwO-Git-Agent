import { useEffect, useState } from 'react';
import { api } from '../api/client';
import type { Provider } from '../api/types';
import { useI18n } from '../i18n';
import { announceUsage } from '../lib/changed';
import { useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';

export function useProviders() {
  const { settings } = useShell();
  const providers = useResource('providers', () => api.get<Provider[]>('/providers'));
  const [chosen, choose] = useState<string | null>(null);
  const id = chosen ?? settings.default_provider ?? 'anthropic';
  const all = providers.data ?? [];
  return {
    providers,
    provider: all.find((item) => item.id === id) ?? all[0],
    choose,
    main: all.filter((item) => item.primary),
    other: all.filter((item) => !item.primary),
    isUsed: (provider: Provider) => provider.id === settings.default_provider,
  };
}

/** Address, model and key of one provider. */
export function useProviderForm(provider: Provider, onSaved: () => Promise<void>) {
  const { t } = useI18n();
  const { settings, saveSettings, notify } = useShell();
  const { busy, run } = useAction();
  const [url, setUrl] = useState(provider.current_url);
  const [model, setModel] = useState(provider.current_model);
  const [key, setKey] = useState('');
  const [models, setModels] = useState<string[]>([]);
  const inUse = settings.default_provider === provider.id;
  useEffect(() => setModel(provider.current_model), [provider.current_model]);

  const path = `/providers/${provider.id}`;
  const store = async () => {
    await api.put(path, { base_url: url, model, key: key || null });
    setKey('');
    await onSaved();
  };
  return {
    url,
    setUrl,
    model,
    setModel,
    key,
    setKey,
    models,
    inUse,
    busy,
    save: () =>
      run('save', async () => {
        await store();
        if (!inUse) await saveSettings({ default_provider: provider.id });
        notify({ tone: 'ok', title: t('models.saved', { provider: provider.name }) });
      }),
    loadModels: () =>
      run('models', async () => {
        await store();
        const names = await api.get<string[]>(`${path}/models`);
        setModels(names);
        if (!model && names[0]) setModel(names[0]);
      }),
    test: () =>
      run('test', async () => {
        await store();
        const { answer } = await api.post<{ answer: string }>(`${path}/test`).finally(announceUsage);
        notify({ tone: 'ok', title: t('models.works', { provider: provider.name, answer: answer.slice(0, 80) }) });
      }),
    canForget: provider.key_place !== null && provider.key_place !== 'environment',
    forget: () =>
      run('forget', async () => {
        await api.remove(`${path}/key`);
        await onSaved();
      }),
    keyHint: provider.key_place
      ? t(`models.key_${provider.key_place}`, { variable: provider.variable ?? '' })
      : t(provider.needs_key ? 'models.key_missing' : 'models.key_optional'),
  };
}

/** Stops the background service after a question. */
export function useQuit() {
  const { t } = useI18n();
  const { confirm } = useShell();
  const { run } = useAction();
  return async () => {
    const agreed = await confirm({
      title: t('settings.quit'),
      lines: [t('settings.quit_text')],
      confirm: t('settings.quit'),
      danger: true,
    });
    if (agreed) await run('quit', () => api.post('/quit'));
  };
}
