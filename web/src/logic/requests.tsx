import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { api } from '../api/client';
import type { GitRequest, ReadDecision, RequestDecision, RequestEnding, Requests } from '../api/requests';
import type { Visits } from '../api/visits';
import { useI18n } from '../i18n';
import { keyOf, mayDecideRead, pending, waitingIn, type Pending } from '../lib/agentRequests';
import { isCovered } from '../lib/windows';
import { announce } from '../lib/changed';
import { desktop, tellOutside } from '../lib/desktop';
import { sameContent } from '../lib/useResource';
import { AGENT_NAMES } from './agents';
import { useAction, useShell } from './shell';
import { useTools } from './tools';
import { useFamily } from './trees';

/** Short, because some agents wait less than a minute. */
const EVERY = 3_000;
const AFTER_AN_ERROR = 5_000;
const WHILE_AT_WORK = 500;
/** Until the button to agree works. Nobody can read faster, but a click may already be on its way. */
const TOO_FAST = 1_000;
/** Until an agent that runs a command itself is probably done with it. Nobody says when. */
const THEIR_TIME = 3_000;

const Context = createContext<{ requests: Pending[]; look: () => Promise<Pending[]> }>({ requests: [], look: async () => [] });

export const useRequests = () => useContext(Context).requests;

/** How many commands stand still in the terminals of agents, asked at this moment. */
export function useHeldNow() {
  const { requests, look } = useContext(Context);
  return async () => (await look().catch(() => requests)).filter((one) => 'held' in one && one.held && !one.working).length;
}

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
  const [requests, setRequests] = useState<Pending[]>([]);
  const take = useCallback((news: Requests) => {
    const all = pending(news);
    setRequests((old) => (sameContent(old, all) ? old : all));
    return all;
  }, []);
  useEffect(() => {
    let on = true;
    const stop = new AbortController();
    const watch = async () => {
      let version: number | null = null;
      let reading = false;
      while (on) {
        const hidden = isHidden();
        if (hidden && !desktop) {
          await pause(2 ** 30);
          continue;
        }
        try {
          const query: { after: number | null } = { after: hidden || reading ? version : null };
          const news: Requests = await api.get<Requests>('/agents/requests', query, undefined, stop.signal);
          version = news.version;
          reading = news.reads.length > 0;
          take(news);
          if (!reading && !isHidden()) await pause(EVERY);
        } catch {
          // The service is being started again.
          if (on) await pause(AFTER_AN_ERROR);
        }
      }
    };
    void watch();
    return () => {
      on = false;
      stop.abort();
    };
  }, []);
  const value = useMemo(
    () => ({
      requests,
      /** At once, after the user has decided. */
      look: async () => {
        const news = await api.get<Requests>('/agents/requests');
        return take(news);
      },
    }),
    [requests, take],
  );
  return <Context value={value}>{children}</Context>;
}

export function useRequestWords() {
  const { t } = useI18n();
  return useMemo(
    () => ({
      name: (request: { name: string | null }) => request.name ?? t('visits.nameless'),
      /** Who wants what. It can be read on a locked screen, so it does not say more. */
      title: (request: Pending) =>
        'agents' in request
          ? t(request.ask ? 'talk_asks.wants' : request.talk ? 'sharing.wants' : 'consent.read', {
              agent: request.agents[0] ?? t('visits.nameless'),
            })
          : t('rehearse.wants', { agent: request.name ?? t('visits.nameless'), operation: t(`operation_kind.${request.operation}`) }),
    }),
    [t],
  );
}

/** Shows a new request, tells it outside of the window, and says how it ended. */
export function RequestOffer() {
  const { t } = useI18n();
  const { notify, reloadProjects } = useShell();
  const { tool, open, close } = useTools();
  const { title } = useRequestWords();
  const family = useFamily();
  const requests = useRequests();
  const told = useRef(new Set<string>());
  const shown = useRef(new Set<string>());
  const known = useRef<Pending[]>([]);

  useEffect(() => {
    for (const request of requests) {
      const key = keyOf(request);
      if (request.working || told.current.has(key)) continue;
      told.current.add(key);
      const head = 'agents' in request && !request.ask ? request.agents[0] ?? t('visits.nameless') : title(request);
      tellOutside(head, request.project_name, () => {
        if (!isCovered()) open({ kind: 'request', id: request.id });
      });
    }
    const gone = known.current.filter((old) => !requests.some((request) => request.id === old.id));
    known.current = requests;
    if (gone.some((one) => 'agents' in one)) void reloadProjects();
    const commands = gone.filter((one): one is GitRequest => 'operation' in one);
    if (commands.length) void tellEndings(commands);
  }, [requests]);

  const tellAll = (project: string) => {
    announce(project);
    // A further folder of the project shows the same history.
    if (family.open && family.home(family.open).id === project) announce(family.open.id);
  };

  const tellEndings = async (gone: GitRequest[]) => {
    const { visits } = await api.get<Visits>('/agents/visits').catch((): Pick<Visits, 'visits'> => ({ visits: [] }));
    for (const request of gone) {
      const visit = visits.find((visit) => visit.id === request.visit);
      const ended = visit?.ended;
      if (ended === 'allowed') setTimeout(() => [request, ...request.also].forEach(({ project }) => tellAll(project)), THEIR_TIME);
      else if (ended === 'done' || ended === 'failed') tellAll(request.project);
      const tone = ended && TONES[ended];
      const what = { operation: t(`operation_kind.${request.operation}`), project: request.project_name };
      if (tone) notify({ tone, title: t(`request.ended_${ended}`, what), detail: visit?.why ?? undefined, stays: ended === 'expired' || ended === 'unsaved' });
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
      if (tool || isCovered()) return;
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

/** Also reachable when there are no recorded conversations at the desks. */
export function useRequestsAtDesk(project: string, folders: string[]) {
  const waiting = waitingIn(useRequests(), project, folders);
  const { title } = useRequestWords();
  const { open } = useTools();
  if (!waiting.length) return undefined;
  return waiting.map((request) => ({
    id: request.id,
    title: title(request),
    subject: 'agents' in request && request.talk && (request.ask
      ? `${AGENT_NAMES[request.talk.agent]} · ${request.talk.title || request.talk.id}`
      : request.talk.title || request.talk.id),
    open: () => open({ kind: 'request', id: request.id }),
  }));
}

/** What the user has decided in this moment needs no message. */
const TONES: Partial<Record<RequestEnding, 'ok' | 'info' | 'problem'>> = {
  done: 'ok',
  failed: 'problem',
  expired: 'info',
  withdrawn: 'info',
  allowed: 'info',
  unsaved: 'problem',
};

/** One request, how long it still waits, and the answer to it. */
export function useRequest(id: string, close: () => void) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const { name } = useRequestWords();
  const { requests, look } = useContext(Context);
  const request = requests.find((request) => request.id === id);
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
    decideRead: (decision: ReadDecision) => {
      if (!request || !('agents' in request) || !mayDecideRead(request, decision)) return;
      return run(decision, async () => {
        await api.post(`/agents/reads/${id}`, { decision });
        // The watch closes this question, including in other windows.
        await look();
      });
    },
    decide: (decision: RequestDecision) =>
      run(decision, async () => {
        await api.post(`/agents/requests/${id}`, { decision, round, reason });
        if (decision === 'agree') setSent(round ?? null);
        else close();
        if (decision === 'never' && request && 'name' in request) {
          notify({ tone: 'ok', title: t('request.stopped', { name: name(request), project: request.project_name }), detail: t('request.stopped_hint') });
        }
        // Otherwise it would still seem to wait, and the window would stay after everything is done.
        const isWorking = async () => (await look().catch(() => [])).some((other) => other.id === id && other.working);
        while (await isWorking()) await pause(WHILE_AT_WORK);
      }),
  };
}
