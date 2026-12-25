import { createContext, useContext, useMemo, type ReactNode } from 'react';
import { api } from '../api/client';
import type { Visit, Visits } from '../api/visits';
import { useI18n } from '../i18n';
import { sameContent, useResource, type Resource } from '../lib/useResource';
import { useAction } from './shell';

/** Short, because an agent is often here only for a moment. */
const EVERY = 5_000;

const Context = createContext<Resource<Visits> | null>(null);

/** Watches which agents outside of this program use its tools. */
export function VisitsProvider({ children }: { children: ReactNode }) {
  const visits = useResource('visits', () => api.get<Visits>('/agents/visits'), EVERY, sameContent);
  const value = useMemo(() => visits, [visits.data, visits.error, visits.loading, visits.reload]);
  return <Context value={value}>{children}</Context>;
}

export function useVisits() {
  const visits = useContext(Context);
  if (!visits) throw new Error('VisitsProvider is missing');
  const { busy, run } = useAction();
  return {
    ...visits,
    busy: busy !== null,
    /** Counts at once, and also after a restart. */
    change: (change: Partial<Pick<Visits, 'paused' | 'shown'>>) =>
      run('visits', async () => {
        await api.put('/agents/visits', change);
        await visits.reload();
      }),
  };
}

/** What to call an agent and what it does. */
export function useVisitWords() {
  const { t } = useI18n();
  return useMemo(() => {
    const name = (visit: Visit) => visit.name ?? t('visits.nameless');
    const did = (visit: Visit) => {
      if (!visit.tool) return t('visits.no_tool');
      const values = { project: visit.project ?? t('visits.no_project'), what: t(`visits.what_${visit.tool}`) };
      return t(visit.refused ? 'visits.tried' : visit.now ? 'visits.doing' : 'visits.did', values);
    };
    return {
      name,
      did,
      /** Why it got nothing. */
      why: ({ refused }: Visit) => refused && t(`visits.refused_${refused}`),
      whole: (visit: Visit) =>
        [`${name(visit)}: ${did(visit)}`, visit.refused && t('visits.refused')].filter(Boolean).join(' · '),
    };
  }, [t]);
}

/** Who is here right now, unless the user does not want to be told. */
export function useVisitNotice() {
  const { data } = useVisits();
  const { whole } = useVisitWords();
  const here = data?.shown ? data.visits.filter((visit) => visit.now) : [];
  const first = here[0];
  if (!first) return null;
  return { first, others: new Set(here.map((visit) => visit.connection)).size - 1, words: whole(first) };
}
