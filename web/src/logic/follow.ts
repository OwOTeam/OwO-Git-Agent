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

/** What a hook is for: telling each step, or holding commands of Git. The service uses these words, too. */
export type HookKind = 'follow' | 'hold';

/** The switch for each agent, and the projects that are followed, or the same for the other hook. */
export function useFollow(kind: HookKind = 'follow') {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const { showTerminal } = useTools();
  const hooks = useResource('agent-hooks', () => api.get<Hooks>('/agents/hooks'));
  useHooksChanged(hooks.reload);
  const { data } = hooks;
  const agents = (kind === 'follow' ? data?.agents : data?.holds) ?? [];
  const projects = (kind === 'follow' ? data?.projects : data?.held) ?? [];
  return {
    ...hooks,
    busy,
    agents,
    projects,
    isFollowed: (project: string) => projects.some(({ id }) => id === project),
    /** Somebody would be heard. */
    isConnected: agents.some(({ state }) => state !== 'off'),
    connect: (agent: Agent, on: boolean) =>
      run(agent, async () => {
        await api.put(`/agents/${agent}/${kind === 'follow' ? 'hook' : 'hold'}`, { on });
        announceHooks();
        notify({ tone: 'ok', replace: `${kind}:${agent}`, title: t(`${kind}.${on ? 'connected' : 'disconnected'}`, { name: AGENT_NAMES[agent] }) });
      }),
    follow: (project: string, on: boolean) =>
      run(project, async () => {
        await api.put(`/projects/${project}/${kind}`, { on });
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
export function useHookSetup(enabled = true) {
  const setup = useResource(enabled ? 'agent-hooks-setup' : null, () => api.get<AgentHook[]>('/agents/hooks/setup'));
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
