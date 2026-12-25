import { createContext, useContext, useMemo, type ReactNode } from 'react';
import { api } from '../api/client';
import type { Stopped, Visit, Visits } from '../api/visits';
import { useI18n } from '../i18n';
import { sameContent, useResource, type Resource } from '../lib/useResource';
import { useRequests, useRequestWords } from './requests';
import { useAction } from './shell';
import type { Tool } from './tools';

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
    /** It may ask for Git commands in this project again. */
    allow: ({ project, name }: Stopped) =>
      run('allow', async () => {
        await api.post('/agents/visits/allow', { project, name });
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
      const project = visit.project ?? t('visits.no_project');
      if (visit.operation) return t('visits.asked', { project, operation: t(`operation_kind.${visit.operation}`) });
      if (visit.tool === 'request_git') return t('visits.asked_something', { project });
      const values = { project, what: t(`visits.what_${visit.tool}`) };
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

export interface VisitNotice {
  title: string;
  detail: string;
  /** Both in one sentence. */
  words: string;
  /** Where a click leads. */
  tool: Tool;
  /** Somebody waits for an answer. */
  asks: boolean;
}

/** Who waits for an answer, or is here right now, unless the user does not want to be told. */
export function useVisitNotice(): VisitNotice | null {
  const { t } = useI18n();
  const { data } = useVisits();
  const { name, did, whole } = useVisitWords();
  const { title } = useRequestWords();
  const request = useRequests().find((request) => !request.working);
  if (request) {
    const [head, detail] = [t('request.waits'), `${title(request)} · ${request.project_name}`];
    return { title: head, detail, words: `${head} · ${detail}`, tool: { kind: 'request', id: request.id }, asks: true };
  }
  const here = data?.shown ? data.visits.filter((visit) => visit.now) : [];
  const first = here[0];
  if (!first) return null;
  const others = new Set(here.map((visit) => visit.connection)).size - 1;
  return {
    title: others ? t('visits.and_others', { name: name(first), count: others }) : name(first),
    detail: first.refused ? `${t('visits.refused')} · ${did(first)}` : did(first),
    words: whole(first),
    tool: { kind: 'visits' },
    asks: false,
  };
}
