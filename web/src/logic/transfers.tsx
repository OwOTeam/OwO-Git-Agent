import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from 'react';
import { api, ApiError, toApiError } from '../api/client';
import type { Transfer, TransferKind } from '../api/transfers';
import type { Project, Status, Summary } from '../api/types';
import { useI18n } from '../i18n';
import { isRunning, isWorthShowing, sortOf } from '../lib/transfers';
import { sameContent, useResource } from '../lib/useResource';
import { syncAvailability, syncSummary } from './syncAvailability';
import { useShell, type Notice } from './shell';
import { useTransferWords } from './transferWords';

const EVERY = 500;
/** Which results were shown already, so that a window that opens again does not repeat them. */
const TOLD = 'owo-transfers-told';
const REMEMBERED = 30;

/** `small`: only the button shows it. `closed`: the user does not want to see it. */
type Look = 'small' | 'closed';

interface Transfers {
  /** What goes on long enough to be shown, also if another window has started it. */
  current: Transfer[];
  look: (one: Transfer) => Look | undefined;
  setLook: (ones: Transfer[], look: Look | undefined) => void;
  /** The one whose details are shown while there are several. */
  chosen: number | null;
  choose: (id: number | null) => void;
  /** Changes whenever somebody opens the card with a button. */
  called: number;
  /** True once after that. */
  takeCall: () => boolean;
  open: (one: Transfer) => void;
  nameOf: (project: string) => string;
  summaryOf: (project: string) => Summary | undefined;
  stop: (transfer: Transfer) => Promise<void>;
  /** Watches while something is under way. Whoever waits for it says how it ended. */
  watch: <T>(
    project: string,
    kind: TransferKind,
    work: () => Promise<T>,
  ) => Promise<{ result?: T; error?: unknown; last?: Transfer }>;
}

const without = (looks: ReadonlyMap<string, Look>, sorts: string[]) =>
  sorts.some((sort) => looks.has(sort)) ? new Map([...looks].filter(([sort]) => !sorts.includes(sort))) : looks;

const Context = createContext<Transfers | null>(null);

export function useTransfers(): Transfers {
  const value = useContext(Context);
  if (!value) throw new Error('TransfersProvider is missing');
  return value;
}

/** A retry can remain visible while somebody changes the repository. */
export function useNoticeSyncReason(action: NonNullable<Notice['action']>) {
  const { t } = useI18n();
  const { summaryOf } = useTransfers();
  const sync = action.sync;
  const summary = sync && summaryOf(sync.project);
  // Only folders outside the project summaries need their own request.
  const toRead = sync && !summary ? sync.project : null;
  const folder = useResource(toRead, () => api.get<Status>(`/projects/${toRead}/status`), toRead ? 4_000 : 0, sameContent);
  if (!sync) return undefined;
  const state = summary ? syncSummary(summary) : folder.data ?? (folder.error ? null : undefined);
  return syncAvailability(t, state)[sync.kind];
}

function readTold(): number[] {
  try {
    const known: unknown = JSON.parse(localStorage.getItem(TOLD) ?? '[]');
    return Array.isArray(known) ? known.filter((id) => typeof id === 'number') : [];
  } catch {
    return [];
  }
}

function writeTold(told: number[]) {
  try {
    localStorage.setItem(TOLD, JSON.stringify(told));
  } catch {
    // Then a result may be shown twice.
  }
}

interface Props {
  /** Also further folders of a project. */
  projects: Project[];
  summaries: Summary[] | undefined;
  children: ReactNode;
}

/** Asks how far everything is, but only while something is under way. */
export function TransfersProvider({ projects, summaries, children }: Props) {
  const { notify, fail, question } = useShell();
  const words = useTransferWords();
  const [all, setAll] = useState<Transfer[]>([]);
  /** By `sortOf`. */
  const [looks, setLooks] = useState<ReadonlyMap<string, Look>>(new Map());
  const [chosen, choose] = useState<number | null>(null);
  const [called, setCalled] = useState(0);
  const call = useRef(false);
  const takeCall = useCallback(() => {
    const fresh = call.current;
    call.current = false;
    return fresh;
  }, []);
  /** How many of this window's own operations are under way. */
  const [own, setOwn] = useState(0);
  const mine = useRef(new Map<string, number>());
  const known = useRef(new Set<number>());
  const names = useMemo(() => new Map(projects.map((project) => [project.id, project.name])), [projects]);
  const nameOf = useCallback((id: string) => names.get(id) ?? '', [names]);
  const latest = useRef({ notify, words, nameOf });
  latest.current = { notify, words, nameOf };

  const load = useCallback(async (): Promise<Transfer[]> => {
    const fresh = await api.get<Transfer[]>('/transfers');
    const told = readTold();
    const before = told.length;
    for (const one of fresh) {
      const first = !known.current.has(one.id);
      known.current.add(one.id);
      // A new operation is shown again, but not the second half of one that was just made small.
      if (first && isRunning(one) && (one.rehearsal || !['pull', 'push', 'tag'].includes(one.kind))) {
        setLooks((old) => without(old, [sortOf(one)]));
      }
      if (!one.end || one.rehearsal || told.includes(one.id)) continue;
      told.push(one.id);
      if (mine.current.has(sortOf(one))) continue;
      const { notify: say, words: word, nameOf: name } = latest.current;
      const said = word.result(one, name(one.project));
      if (said) say(said);
    }
    if (told.length > before) writeTold(told.slice(-REMEMBERED));
    // Everything on the page that shows a button would be drawn again.
    setAll((old) => (sameContent(old, fresh) ? old : fresh));
    return fresh;
  }, []);

  // Other windows, and what went on before this one was opened.
  const elsewhere = summaries?.some((summary) => summary.transferring) ?? false;
  // A result names its project, so that has to be known.
  const ready = names.size > 0;
  useEffect(() => {
    if (ready) load().catch(() => undefined);
  }, [ready, load, elsewhere, summaries]);

  // As long as the user has not answered, nothing of ours is under way.
  const going = all.some(isRunning) || (own > 0 && question === null);
  useEffect(() => {
    if (!going) return;
    let over = false;
    let timer: ReturnType<typeof setTimeout>;
    const ask = async () => {
      // Nobody looks. What ends meanwhile stays known to the service for a minute.
      if (document.visibilityState === 'visible') await load().catch(() => undefined);
      if (!over) timer = setTimeout(() => void ask(), EVERY);
    };
    timer = setTimeout(() => void ask(), EVERY);
    return () => {
      over = true;
      clearTimeout(timer);
    };
  }, [going, load]);

  const watch = useCallback<Transfers['watch']>(
    async (project, kind, work) => {
      const sort = sortOf({ project, kind });
      const add = (by: number) => {
        const count = (mine.current.get(sort) ?? 0) + by;
        if (count > 0) mine.current.set(sort, count);
        else mine.current.delete(sort);
        setOwn((old) => old + by);
      };
      const before = new Set(known.current);
      add(1);
      // It was asked for just now, so it is shown again.
      setLooks((old) => without(old, [sort]));
      try {
        const done = await work().then(
          (result) => ({ result }),
          (error: unknown) => ({ error }),
        );
        const fresh = await load().catch(() => []);
        const last = fresh.findLast((one) => sortOf(one) === sort && one.end && !before.has(one.id));
        return { ...done, last };
      } finally {
        add(-1);
      }
    },
    [load],
  );

  const setLook = useCallback((ones: Transfer[], look: Look | undefined) => {
    const sorts = ones.map(sortOf);
    setLooks((old) => (look ? new Map([...old, ...sorts.map((sort) => [sort, look] as const)]) : without(old, sorts)));
    if (look) choose(null);
  }, []);
  const open = useCallback(
    (one: Transfer) => {
      setLook([one], undefined);
      choose(one.id);
      call.current = true;
      setCalled((old) => old + 1);
    },
    [setLook],
  );
  const stop = useCallback(
    async (transfer: Transfer) => {
      try {
        await api.post(`/transfers/${transfer.id}/stop`);
        await load();
      } catch (reason) {
        // It has just ended by itself, and its own message says so.
        if (toApiError(reason).code !== 'transfer_settled') {
          fail(reason, undefined, { project: nameOf(transfer.project), operation: words.stop(transfer) });
        }
      }
    },
    [fail, load, nameOf, words],
  );

  const value = useMemo<Transfers>(
    () => ({
      current: all.filter(isWorthShowing),
      look: (one) => looks.get(sortOf(one)),
      setLook,
      chosen,
      choose,
      called,
      takeCall,
      open,
      nameOf,
      summaryOf: (project) => summaries?.find((summary) => summary.id === project),
      stop,
      watch,
    }),
    [all, looks, setLook, chosen, called, takeCall, open, nameOf, summaries, stop, watch],
  );
  return <Context value={value}>{children}</Context>;
}

/** How it went, for the message about it. */
export interface Carried {
  last?: Transfer;
}

export interface Ways {
  /** Does the same once more. */
  again?: () => void;
  fetch?: () => void;
}

/** Runs what talks to a remote. It can be watched meanwhile. What went wrong with the connection is told here. */
export function useWatched() {
  const { watch } = useTransfers();
  const { notify, dismiss } = useShell();
  const words = useTransferWords();
  const failures = useRef(new Map<string, number>());
  return async <T,>(
    project: Project,
    kind: TransferKind,
    work: () => Promise<T>,
    ways: Ways = {},
  ): Promise<Carried & { result: T }> => {
    const { result, error, last } = await watch(project.id, kind, work);
    const failure = failures.current.get(project.id);
    if (failure !== undefined) dismiss(failure);
    failures.current.delete(project.id);
    if (error === undefined) return { result: result as T, last };
    const said = last && words.trouble(last, project.name, ways);
    if (!said) throw error;
    failures.current.set(project.id, notify(said));
    // Somebody has said it already.
    throw new ApiError('cancelled', '');
  };
}
