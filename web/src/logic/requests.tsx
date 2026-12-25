import { createContext, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { api } from '../api/client';
import type { GitRequest, RequestDecision, RequestEnding, Requests } from '../api/requests';
import type { Visits } from '../api/visits';
import { useI18n } from '../i18n';
import { announce } from '../lib/changed';
import { desktop, tellOutside } from '../lib/desktop';
import { sameContent } from '../lib/useResource';
import { useAction, useShell } from './shell';
import { useTools } from './tools';

/** Short, because some agents wait less than a minute. */
const EVERY = 3_000;
const AFTER_AN_ERROR = 5_000;
/** Until the button to agree works. Nobody can read faster, but a click may already be on its way. */
const TOO_FAST = 1_000;

const Context = createContext<GitRequest[]>([]);

export const useRequests = () => useContext(Context);

const isHidden = () => document.visibilityState === 'hidden';

/** Ends early if the window is shown or hidden. */
const pause = (time: number) =>
  new Promise<void>((resolve) => {
    const end = () => {
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', end);
      resolve();
    };
    const timer = setTimeout(end, time);
    document.addEventListener('visibilitychange', end);
  });

/**
 * Agents that wait for an answer. A browser slows down the timers of a hidden
 * page, so the window of this program then has the service wait for news. A
 * hidden tab of a browser could not tell anybody.
 */
export function RequestsProvider({ children }: { children: ReactNode }) {
  const [requests, setRequests] = useState<GitRequest[]>([]);
  useEffect(() => {
    let on = true;
    let version: number | null = null;
    const stop = new AbortController();
    const look = async () => {
      while (on) {
        const hidden = isHidden();
        if (hidden && !desktop) {
          await pause(2 ** 30);
          continue;
        }
        try {
          const query = { after: hidden ? version : null };
          const news = await api.get<Requests>('/agents/requests', query, undefined, stop.signal);
          version = news.version;
          setRequests((old) => (sameContent(old, news.requests) ? old : news.requests));
          if (!isHidden()) await pause(EVERY);
        } catch {
          // The service is being started again.
          if (on) await pause(AFTER_AN_ERROR);
        }
      }
    };
    void look();
    return () => {
      on = false;
      stop.abort();
    };
  }, []);
  return <Context value={requests}>{children}</Context>;
}

export function useRequestWords() {
  const { t } = useI18n();
  return useMemo(
    () => ({
      name: (request: { name: string | null }) => request.name ?? t('visits.nameless'),
      /** Who wants what. It can be read on a locked screen, so it does not say more. */
      title: ({ name, operation }: GitRequest) =>
        t('rehearse.wants', { agent: name ?? t('visits.nameless'), operation: t(`operation_kind.${operation}`) }),
    }),
    [t],
  );
}

/** Shows a new request, tells it outside of the window, and says how it ended. */
export function RequestOffer() {
  const { t } = useI18n();
  const { notify } = useShell();
  const { tool, open, close } = useTools();
  const { title } = useRequestWords();
  const requests = useRequests();
  const told = useRef(new Set<string>());
  const shown = useRef(new Set<string>());
  const known = useRef<GitRequest[]>([]);

  useEffect(() => {
    for (const request of requests) {
      const key = keyOf(request);
      if (request.working || told.current.has(key)) continue;
      told.current.add(key);
      tellOutside(title(request), request.project_name, () => open({ kind: 'request', id: request.id }));
    }
    const gone = known.current.filter((old) => !requests.some((request) => request.id === old.id));
    known.current = requests;
    if (gone.length) void tellEndings(gone);
  }, [requests]);

  const tellEndings = async (gone: GitRequest[]) => {
    const { visits } = await api.get<Visits>('/agents/visits').catch((): Pick<Visits, 'visits'> => ({ visits: [] }));
    for (const request of gone) {
      const ended = visits.find((visit) => visit.id === request.visit)?.ended;
      if (ended === 'done' || ended === 'failed') announce(request.project);
      const tone = ended && TONES[ended];
      if (tone) notify({ tone, title: t(`request.ended_${ended}`), detail: `${title(request)} · ${request.project_name}`, stays: ended === 'expired' });
    }
  };

  const next = requests.find((request) => !request.working && !shown.current.has(keyOf(request)));
  useEffect(() => {
    if (!next) return;
    if (tool?.kind === 'request' && tool.id === next.id) {
      // The window is open already and shows the new question by itself.
      shown.current.add(keyOf(next));
      return;
    }
    // Never on top of something else. It can also be opened from the list of projects.
    const ask = () => {
      if (document.querySelector('dialog[open]')) return;
      clearInterval(timer);
      shown.current.add(keyOf(next));
      open({ kind: 'request', id: next.id });
    };
    const timer = setInterval(ask, 400);
    ask();
    return () => clearInterval(timer);
  }, [next && keyOf(next), tool]);

  // Nothing is left to decide in this window.
  const lost = tool?.kind === 'request' && !requests.some((request) => request.id === tool.id);
  useEffect(() => {
    if (lost) close();
  }, [lost]);
  return null;
}

const keyOf = ({ id, round }: GitRequest) => `${id}:${round}`;

/** What the user has decided in this moment needs no message. */
const TONES: Partial<Record<RequestEnding, 'ok' | 'info' | 'problem'>> = {
  done: 'ok',
  failed: 'problem',
  expired: 'info',
  withdrawn: 'info',
};

/** One request, how long it still waits, and the answer to it. */
export function useRequest(id: string, close: () => void) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const { name } = useRequestWords();
  const request = useRequests().find((request) => request.id === id);
  const [reason, setReason] = useState('');
  const [ready, setReady] = useState<number | null>(null);
  const [now, setNow] = useState(Date.now);
  const round = request?.round;
  useEffect(() => {
    if (round === undefined) return;
    const timer = setTimeout(() => setReady(round), TOO_FAST);
    return () => clearTimeout(timer);
  }, [round]);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, []);
  const [sent, setSent] = useState<number | null>(null);
  return {
    request,
    reason,
    setReason,
    /** Seconds. */
    left: request ? Math.max(0, Math.round((Date.parse(request.ends) - now) / 1000)) : 0,
    /** It was there long enough to be read, also after it became another question. */
    ready: ready === round,
    busy,
    /** From the click until the service has said how it went. */
    working: !!request && (request.working || sent === request.round),
    decide: (decision: RequestDecision) =>
      run(decision, async () => {
        await api.post(`/agents/requests/${id}`, { decision, round, reason });
        if (decision === 'agree') return setSent(round ?? null);
        close();
        if (decision === 'never' && request) {
          notify({ tone: 'ok', title: t('request.stopped', { name: name(request), project: request.project_name }), detail: t('request.stopped_hint') });
        }
      }),
  };
}
