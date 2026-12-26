import { useEffect, useRef } from 'react';
import { api } from '../api/client';
import type { Desk } from '../api/desks';
import type { AgentHook, FollowNews, Hooks } from '../api/follow';
import type { Agent } from '../api/types';
import { useI18n } from '../i18n';
import { announceHooks, useHooksChanged } from '../lib/changed';
import { useResource } from '../lib/useResource';
import { AGENT_NAMES } from './agents';
import { useAction, useShell } from './shell';
import { useTools } from './tools';

/** After an error, for example while the service starts again. */
const PATIENCE = 5_000;
/** Agents can make many steps in a second, and reading all of them again has its price. */
const PAUSE = 1_000;

/** The switch for each agent, and the projects that are followed. */
export function useFollow() {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const { showTerminal } = useTools();
  const hooks = useResource('agent-hooks', () => api.get<Hooks>('/agents/hooks'));
  useHooksChanged(hooks.reload);
  return {
    ...hooks,
    busy,
    isFollowed: (project: string) => hooks.data?.projects.some(({ id }) => id === project) ?? false,
    /** Somebody would be heard. */
    isConnected: hooks.data?.agents.some(({ state }) => state !== 'off') ?? false,
    connect: (agent: Agent, on: boolean) =>
      run(agent, async () => {
        await api.put(`/agents/${agent}/hook`, { on });
        announceHooks();
        notify({ tone: 'ok', title: t(on ? 'follow.connected' : 'follow.disconnected', { name: AGENT_NAMES[agent] }) });
      }),
    follow: (project: string, on: boolean) =>
      run(project, async () => {
        await api.put(`/projects/${project}/follow`, { on });
        announceHooks();
      }),
    /** Codex asks the user about each hook, and only in its own window. */
    openCodex: (project: { id: string; name: string }) =>
      run('codex', async () => {
        const base = `/projects/${project.id}/terminals`;
        const terminal = await api.post<{ id: string }>(base, { columns: 100, rows: 24 });
        await api.post(`${base}/${terminal.id}/input`, { text: 'codex\r' });
        showTerminal(project, true);
        notify({ tone: 'info', title: t('follow.codex_opened', { project: project.name }), detail: t('follow.codex_then') });
      }),
  };
}

export type FollowState = ReturnType<typeof useFollow>;

/** What can be switched on. It starts both agents for a moment, so only the settings ask for it. */
export function useHookSetup() {
  const setup = useResource('agent-hooks-setup', () => api.get<AgentHook[]>('/agents/hooks/setup'));
  useHooksChanged(setup.reload);
  return setup;
}

/** The user has answered in the terminal of the agent, which nobody else says. */
export function useAnswered(project: string, onDone: () => Promise<unknown>) {
  const { busy, run } = useAction();
  return {
    busy: busy !== null,
    answered: ({ agent, id }: Desk, since: number) =>
      run('answered', async () => {
        await api.post(`/projects/${project}/board/desks/${agent}/${encodeURIComponent(id)}/answered`, { since });
        await onDone();
      }),
  };
}

/**
 * Calls `onNews` as soon as an agent has made a step in this project. Only
 * while the page can be seen: each window that waits keeps a connection, and a
 * browser has only six of them.
 */
export function useFollowNews(project: string, isFollowed: boolean, onNews: () => Promise<unknown>) {
  const tell = useRef(onNews);
  tell.current = onNews;
  useEffect(() => {
    if (!isFollowed) return;
    let stop: AbortController | null = null;
    const listen = async (signal: AbortSignal) => {
      let after: number | null = null;
      while (!signal.aborted) {
        try {
          const news: FollowNews = await api.get<FollowNews>('/agents/news', { after }, undefined, signal);
          after = news.number;
          if (news.projects.includes(project) && !signal.aborted) await tell.current();
          // Also when only others are busy: their steps end the waiting, too.
          await wait(PAUSE);
        } catch {
          // The page still reads everything every few seconds.
          await wait(PATIENCE);
        }
      }
    };
    const look = () => {
      stop?.abort();
      stop = document.visibilityState === 'visible' ? new AbortController() : null;
      if (stop) void listen(stop.signal);
    };
    look();
    document.addEventListener('visibilitychange', look);
    return () => {
      stop?.abort();
      document.removeEventListener('visibilitychange', look);
    };
  }, [project, isFollowed]);
}

const wait = (time: number) => new Promise((resolve) => setTimeout(resolve, time));
