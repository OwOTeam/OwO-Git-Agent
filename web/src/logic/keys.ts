import { useCallback, useState } from 'react';
import { api } from '../api/client';
import type { Provider, ProviderKey } from '../api/types';
import { useI18n } from '../i18n';
import { announceModels, announceUsage } from '../lib/changed';
import { useAction, useShell } from './shell';

/** What a key is called: the name the user gave it, or its place in the list. */
export function useKeyName() {
  const { t } = useI18n();
  return useCallback(
    (keys: { id: string; alias: string }[], id: string) => {
      const at = keys.findIndex((key) => key.id === id);
      const alias = keys[at]?.alias;
      if (id === 'environment') return t('models.key_from', { variable: alias ?? '' });
      return alias || (id === 'main' ? t('models.key_main') : t('models.key_number', { count: at + 1 }));
    },
    [t],
  );
}

/** The keys of one provider. One of them is used for requests. */
export function useKeys(provider: Provider, onSaved: () => Promise<void>) {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const { busy, run } = useAction();
  const nameOf = useKeyName();
  /** Shown at once, before the answer is there. */
  const [chosen, choose] = useState<string | null>(null);
  const path = `/providers/${provider.id}/keys`;
  const name = (key: ProviderKey) => nameOf(provider.keys, key.id);
  const done = async (title: string) => {
    announceModels();
    await onSaved();
    // Another key can belong to another account.
    announceUsage();
    notify({ tone: 'ok', title });
  };
  return {
    busy,
    name,
    isUsed: (key: ProviderKey) => (chosen === null ? key.used : key.id === chosen),
    use: async (key: ProviderKey) => {
      choose(key.id);
      await run(key.id, async () => {
        await api.put(`${path}/${key.id}`, { alias: key.alias, key: null, used: true });
        await done(t('models.key_switched', { name: name(key) }));
      });
      choose(null);
    },
    remove: async (key: ProviderKey) => {
      const agreed = await confirm({
        title: t('models.key_remove_title', { name: name(key) }),
        lines: [t('models.key_remove_text')],
        confirm: t('models.forget'),
        danger: true,
      });
      if (!agreed) return;
      await run(key.id, async () => {
        await api.remove(`${path}/${key.id}`);
        await done(t('models.key_removed', { name: name(key) }));
      });
    },
  };
}

/** A new key, or another name or key for one that exists. */
export function useKeyForm(provider: Provider, old: ProviderKey | null, onSaved: () => Promise<void>, onDone: () => void) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const [alias, setAlias] = useState(old?.alias ?? '');
  const [key, setKey] = useState('');
  const valid = old !== null || key.trim() !== '';
  const path = `/providers/${provider.id}/keys`;
  return {
    alias,
    setAlias,
    key,
    setKey,
    valid,
    busy: busy !== null,
    save: () =>
      run('save', async () => {
        if (!valid) return;
        if (old) await api.put(`${path}/${old.id}`, { alias, key: key || null, used: false });
        else await api.post(path, { alias, key });
        announceModels();
        await onSaved();
        announceUsage();
        notify({ tone: 'ok', title: t(old ? 'models.key_changed' : 'models.key_added') });
        onDone();
      }),
  };
}
