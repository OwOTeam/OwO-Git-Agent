import { useEffect, useState } from 'react';
import { api, toApiError, type ApiError } from '../api/client';
import type { Answers, McpMarket, McpMarketDetail, McpMarketUpdate, McpSetting, McpWay } from '../api/mcp';
import type { Project, ToolServer } from '../api/types';
import { useI18n } from '../i18n';
import { firstAnswers, givenAnswers, isComplete, isEnough, type Place } from '../lib/mcp';
import { keepsText } from '../lib/unsaved';
import { useResource } from '../lib/useResource';
import type { ToolServersState } from './servers';
import { useAction, useShell } from './shell';

const BASE = '/mcp-market';
/** Every search goes to somebody else, so it waits until the word is finished. */
const PAUSE = 600;

/** The directory of MCP servers: whether it may be asked, and what it says. */
export function useMcpMarket() {
  const state = useResource('mcp-market', () => api.get<McpMarket>(BASE));
  const { busy, run } = useAction();
  const [typed, setTyped] = useState('');
  const [words, setWords] = useState('');
  const [place, setPlace] = useState<Place>('all');
  useEffect(() => {
    const timer = setTimeout(() => setWords(typed.trim()), PAUSE);
    return () => clearTimeout(timer);
  }, [typed]);
  const agreed = state.data?.agreed ?? false;
  const asks = agreed && isEnough(words);
  const found = useResource(asks ? `mcp-market:${words}` : null, () => api.get<McpMarket>(BASE, { q: words }));
  return {
    state,
    busy,
    agreed,
    /** Null if this version has no market. */
    host: state.data?.host ?? null,
    agree: (yes: boolean) => run('agree', () => api.put(BASE, { agreed: yes }).then(state.reload)),
    typed,
    setTyped,
    /** At once, without waiting for the pause. */
    search: () => setWords(typed.trim()),
    /** There is something to ask, and it was not too short. */
    asks,
    tooShort: words !== '' && !isEnough(words),
    found,
    place,
    setPlace,
  };
}

export type McpMarketState = ReturnType<typeof useMcpMarket>;

/** Projects whose code no cloud model may see, or where nobody has decided yet. */
export function usePrivateProjects() {
  const { data } = useResource('mcp-projects', () => api.get<{ projects: Project[] }>('/projects'));
  return data?.projects.filter((project) => project.ai_policy !== 'allow') ?? [];
}

/** Asks for new versions, but only when somebody clicks. */
export function useNewVersions(servers: ToolServersState) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  return {
    busy: busy === 'check',
    check: () =>
      run('check', async () => {
        const list = await api.post<ToolServer[]>(`${BASE}/check`);
        await servers.list.reload();
        const count = list.filter((server) => server.origin?.news).length;
        if (!count) notify({ tone: 'info', title: t('mcp.all_new') });
        else notify({ tone: 'attention', title: t('mcp.found_new', { count }) });
      }),
  };
}

/** Windows in which somebody has filled in something. */
const filling = new Set<symbol>();
keepsText(() => filling.size > 0);

/** What the user fills in. Answers stay when the settings change. */
function useAnswers(settings: McpSetting[]) {
  const [typed, setTyped] = useState<Answers>({});
  const begun = Object.values(typed).some((answer) => answer.trim());
  useEffect(() => {
    if (!begun) return;
    const mine = Symbol('answers');
    filling.add(mine);
    return () => void filling.delete(mine);
  }, [begun]);
  const answers = firstAnswers(settings, typed);
  return {
    answers,
    fill: (id: string, answer: string) => setTyped((old) => ({ ...old, [id]: answer })),
    complete: isComplete(settings, answers),
    given: givenAnswers(settings, answers),
  };
}

function useSending() {
  const [error, setError] = useState<ApiError | null>(null);
  const [busy, setBusy] = useState(false);
  const send = async <T>(action: () => Promise<T>): Promise<T | null> => {
    setBusy(true);
    setError(null);
    try {
      return await action();
    } catch (reason) {
      setError(toApiError(reason));
      return null;
    } finally {
      setBusy(false);
    }
  };
  return { error, busy, send, clear: () => setError(null) };
}

/** One server of the directory, before it is added. */
export function useAddition(name: string) {
  const detail = useResource(`mcp-market-detail:${name}`, () => api.get<McpMarketDetail>(`${BASE}/detail`, { name }));
  const [kind, setKind] = useState<McpWay['kind'] | null>(null);
  const ways = detail.data?.server.ways ?? [];
  const way = ways.find((item) => item.kind === kind) ?? ways[0];
  const form = useAnswers(way?.settings ?? []);
  const { error, busy, send, clear } = useSending();
  return {
    detail,
    way,
    setKind,
    form,
    error,
    busy,
    /** After the directory has changed: shows what it says now. */
    lookAgain: async () => {
      clear();
      await detail.reload();
    },
    add: () =>
      send(() => {
        const { server, hash } = detail.data!;
        const title = [...server.title].slice(0, 60).join('');
        return api.post<ToolServer>(`${BASE}/add`, { name, hash, way: way!.kind, title, answers: form.given });
      }),
  };
}

/** What a newer version changes. */
export function useServerUpdate(server: ToolServer) {
  const path = `/mcp-servers/${server.id}/update`;
  const update = useResource(`mcp-update:${server.id}`, () => api.get<McpMarketUpdate>(path));
  const form = useAnswers(update.data?.settings ?? []);
  const { error, busy, send, clear } = useSending();
  return {
    update,
    form,
    error,
    busy,
    lookAgain: async () => {
      clear();
      await update.reload();
    },
    install: () => send(() => api.post<ToolServer>(path, { hash: update.data!.hash, answers: form.given })),
  };
}
