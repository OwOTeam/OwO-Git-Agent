import { useEffect, useRef, useState } from 'react';
import { api } from '../api/client';
import type { ChatGpt, Provider } from '../api/types';
import { useI18n } from '../i18n';
import { announceUsage } from '../lib/changed';
import { useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';

/** Where the limits of the plan and of this program are shown and set. */
export const CHATGPT_USAGE = 'https://chatgpt.com/settings/usage';

/** The ChatGPT account whose plan answers questions. */
export function useChatGpt(onChanged: () => Promise<unknown>) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const [waits, setWaits] = useState(false);
  const account = useResource('chatgpt', () => api.get<ChatGpt>('/chatgpt'), waits ? 1000 : 0);
  const { data, reload } = account;
  const url = data?.url ?? null;
  const signedIn = data?.signed_in ?? false;
  const before = useRef(false);
  useEffect(() => {
    setWaits(url !== null);
    // The browser has come back.
    if (before.current && url === null) {
      void onChanged();
      announceUsage();
      if (signedIn) notify({ tone: 'ok', title: t('chatgpt.welcome') });
    }
    before.current = url !== null;
  }, [url, signedIn, onChanged, notify, t]);

  const models = useResource(signedIn ? 'chatgpt-models' : null, () => api.get<string[]>('/providers/chatgpt/models'));
  return {
    account,
    models,
    busy,
    signIn: (other: boolean) =>
      run('sign-in', async () => {
        const page = await api.post<{ url: string }>('/chatgpt/sign-in', { other });
        // If the browser does not allow it, the link is there as well.
        window.open(page.url, '_blank', 'noopener');
        await reload();
        setWaits(true);
      }),
    cancel: () => run('cancel', () => api.remove('/chatgpt/sign-in').then(reload)),
    signOut: () =>
      run('sign-out', async () => {
        const { everywhere } = await api.remove<{ everywhere: boolean }>('/chatgpt');
        await Promise.all([reload(), onChanged()]);
        notify(everywhere ? { tone: 'ok', title: t('chatgpt.signed_out') } : { tone: 'attention', title: t('chatgpt.signed_out_here') });
      }),
    choose: (model: string) =>
      run('model', async () => {
        await api.put<Provider>('/providers/chatgpt', { base_url: '', model, key: null });
        await Promise.all([reload(), onChanged()]);
      }),
  };
}

export type ChatGptState = ReturnType<typeof useChatGpt>;
