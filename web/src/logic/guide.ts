import { createElement, createContext, useContext, useMemo, useState, type ReactNode } from 'react';
import { api } from '../api/client';
import type { Provider, Signing } from '../api/types';
import { useResource } from '../lib/useResource';
import { useShell } from './shell';

export const PAGES = ['welcome', 'projects', 'tour', 'ready'] as const;
export type GuidePage = (typeof PAGES)[number];

interface Guide {
  page: GuidePage | null;
  go: (page: GuidePage) => void;
  /** Skipping counts as done: nobody wants to be asked twice. */
  finish: () => void;
}

const Context = createContext<Guide | null>(null);

export function useGuide(): Guide {
  const value = useContext(Context);
  if (!value) throw new Error('GuideProvider is missing');
  return value;
}

/** The guide opens by itself once, and from the settings whenever wanted. */
export function GuideProvider({ children }: { children: ReactNode }) {
  const { settings, saveSettings } = useShell();
  const [page, go] = useState<GuidePage | null>(settings.guide_done ? null : 'welcome');
  const value = useMemo<Guide>(
    () => ({
      page,
      go,
      finish: () => {
        go(null);
        if (!settings.guide_done) void saveSettings({ guide_done: true });
      },
    }),
    [page, settings.guide_done, saveSettings],
  );
  return createElement(Context, { value }, children);
}

export type CheckState = 'ready' | 'open' | 'unknown';

/** What is set up already. Everything here can wait. */
export function useReadiness() {
  const signing = useResource('guide-signing', () => api.get<Signing>('/signing'));
  const providers = useResource('guide-providers', () => api.get<Provider[]>('/providers'));
  const { settings } = useShell();
  const state = (loaded: unknown, ready: unknown): CheckState => (!loaded ? 'unknown' : ready ? 'ready' : 'open');
  return {
    name: state(signing.data, signing.data?.name && signing.data.email),
    person: signing.data && `${signing.data.name ?? ''} ${signing.data.email ? `<${signing.data.email}>` : ''}`.trim(),
    signing: state(signing.data, signing.data?.key && signing.data.sign_commits),
    ai: state(providers.data, settings.default_provider),
  };
}
