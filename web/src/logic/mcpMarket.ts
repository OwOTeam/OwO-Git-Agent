import { useEffect, useState } from 'react';
import { api, toApiError, type ApiError } from '../api/client';
import type {
  Answers,
  McpMarket,
  McpMarketDetail,
  McpMarketShown,
  McpMarketUpdate,
  McpSetting,
  McpUpdateShown,
  McpWay,
} from '../api/mcp';
import type { Project, ToolServer } from '../api/types';
import { useI18n } from '../i18n';
import { answersTo, isComplete, isEnough, type Place } from '../lib/mcp';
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
        const list = await api.post<ToolServer[]>(`${BASE}/check`).finally(servers.list.reload);
        const news = list.flatMap((server) => server.origin?.news ?? []);
        const unknown = news.filter(({ kind }) => kind === 'unknown').length;
        const count = news.length - unknown;
        const text = unknown ? t('mcp.unchecked', { count: unknown }) : undefined;
        if (count) notify({ tone: 'attention', title: t('mcp.found_new', { count }), text });
        else if (unknown) notify({ tone: 'attention', title: text! });
        else notify({ tone: 'info', title: t('mcp.all_new') });
      }),
  };
}

/** Windows in which somebody has filled in something. */
const filling = new Set<symbol>();
keepsText(() => filling.size > 0);

/** What the user types. The service adds the defaults, so that what it shows and what it keeps are the same. */
function useAnswers() {
  const [typed, setTyped] = useState<Answers>({});
  const begun = Object.values(typed).some((answer) => answer.trim());
  useEffect(() => {
    if (!begun) return;
    const mine = Symbol('answers');
    filling.add(mine);
    return () => void filling.delete(mine);
  }, [begun]);
  return { typed, fill: (id: string, answer: string) => setTyped((old) => ({ ...old, [id]: answer })) };
}

/** Whoever types does not want an answer for every letter. */
const REST = 150;

/**
 * What would be kept with these answers. While that is asked for, the last
 * answer about the same `thing` stays, and nobody can agree.
 */
function useShown<T>(path: string | null, thing: string, body: object) {
  // The same question can get another answer, once the directory was asked again.
  const [round, setRound] = useState(0);
  const wanted = path && JSON.stringify([path, body, round]);
  const [last, setLast] = useState<{ of: string; thing: string; shown?: T; error?: ApiError }>();
  useEffect(() => {
    if (!wanted) return;
    let late = false;
    const [to, what] = JSON.parse(wanted) as [string, object];
    const timer = setTimeout(async () => {
      const answer = await api.post<T>(to, what).then(
        (shown) => ({ shown }),
        (reason) => ({ error: toApiError(reason) }),
      );
      if (!late) setLast((old) => ({ of: wanted, thing, ...(old?.thing === thing && { shown: old.shown }), ...answer }));
    }, REST);
    return () => {
      late = true;
      clearTimeout(timer);
    };
  }, [wanted, thing]);
  const isNow = wanted !== null && last?.of === wanted;
  return {
    shown: last?.thing === thing ? last.shown : undefined,
    isNow: isNow && !last.error,
    error: isNow ? last.error : undefined,
    again: () => setRound((old) => old + 1),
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
  const settings = way?.settings ?? [];
  const { typed, fill } = useAnswers();
  const answers = answersTo(settings, typed);
  const wish = { hash: detail.data?.hash, way: way?.kind, answers };
  const shown = useShown<McpMarketShown>(way ? `${BASE}/shown` : null, way?.kind ?? '', wish);
  const { error, busy, send, clear } = useSending();
  return {
    detail,
    way,
    setKind,
    typed,
    fill,
    shown: shown.shown,
    error: error ?? shown.error ?? null,
    busy,
    ready: shown.isNow && isComplete(settings, typed),
    /** After the directory has changed: shows what it says now. */
    lookAgain: async () => {
      clear();
      await detail.reload();
      shown.again();
    },
    add: () =>
      send(() => {
        const title = [...detail.data!.server.title].slice(0, 60).join('');
        return api.post<ToolServer>(`${BASE}/add`, { ...wish, name, title, seen: shown.shown!.seen });
      }),
  };
}

/** What a newer version changes. */
export function useServerUpdate(server: ToolServer) {
  const path = `/mcp-servers/${server.id}/update`;
  const update = useResource(`mcp-update:${server.id}`, () => api.get<McpMarketUpdate>(path));
  const { data } = update;
  const { typed, fill } = useAnswers();
  // Which settings are open depends on the answers, for example on the server that is chosen.
  const [settings, setSettings] = useState<McpSetting[]>([]);
  const wish = { hash: data?.hash, answers: answersTo(settings, typed) };
  const { shown, isNow, error: wrong, again } = useShown<McpUpdateShown>(data && !data.refusal ? `${path}/shown` : null, '', wish);
  useEffect(() => {
    if (shown) setSettings(shown.settings);
  }, [shown]);
  const { error, busy, send, clear } = useSending();
  return {
    update,
    shown,
    typed,
    fill,
    error: error ?? wrong ?? null,
    busy,
    ready: isNow && isComplete(shown!.settings, typed),
    lookAgain: async () => {
      clear();
      await update.reload();
      again();
    },
    install: () => send(() => api.post<ToolServer>(path, { ...wish, seen: shown!.seen })),
  };
}
