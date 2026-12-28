import { createContext, useContext, useMemo, useState, type ReactNode } from 'react';
import { api } from '../api/client';
import type { Outlook, Preparation, Suggestion } from '../api/takeover';
import type { FileChange, Project, Status } from '../api/types';
import { useI18n } from '../i18n';
import { announce, useChanged } from '../lib/changed';
import { useKept } from '../lib/kept';
import { withRules } from '../lib/rules';
import { sameContent, useResource } from '../lib/useResource';
import type { Workspace } from './Root';
import { addFrom, useAdding } from './adding';
import { useSecretCheck } from './secrets';
import { useAction, useShell } from './shell';

/** A folder that may become a project, or a project before its first commit. */
export type Takeover = { folder: string } | { project: Project };

interface Value {
  current: Takeover | null;
  /** Without a folder, the window asks for one. */
  takeOver: (folder?: string) => void;
  prepare: (project: Project) => void;
  close: () => void;
}

const Context = createContext<Value | null>(null);

export function useTakeover(): Value {
  const value = useContext(Context);
  if (!value) throw new Error('TakeoverProvider is missing');
  return value;
}

export function TakeoverProvider({ children }: { children: ReactNode }) {
  const [current, setCurrent] = useState<Takeover | null>(null);
  const value = useMemo<Value>(
    () => ({
      current,
      takeOver: (folder = '') => setCurrent({ folder }),
      prepare: (project) => setCurrent({ project }),
      close: () => setCurrent(null),
    }),
    [current],
  );
  return <Context value={value}>{children}</Context>;
}

/** Looks at a folder, says what would happen, and does it. */
export function useTakeOver(start: string, workspace: Workspace) {
  const { openSettings } = useShell();
  const { prepare, close } = useTakeover();
  const { busy, run } = useAction();
  const [folder, setFolder] = useState(start);
  const [asked, setAsked] = useState(start.trim());
  const [name, setName] = useState<string | null>(null);
  const outlook = useResource(asked && `takeover:${asked}`, () => api.post<Outlook>('/takeover/look', { folder: asked }));
  // What is shown belongs to the folder in the field.
  const current = asked !== '' && folder.trim() === asked;
  const seen = current ? outlook.data : undefined;
  const branch = name ?? seen?.branch ?? '';

  /** The new project comes to the front, and whatever was open before goes away. */
  const show = async (project: Project) => {
    await workspace.refresh();
    workspace.select(project.id);
    workspace.setDialog(null);
    openSettings(null);
  };
  const add = useAdding((project) => void show(project).then(close));
  return {
    folder,
    setFolder,
    /** Picked in the window of the system, so it is complete and can be looked at. */
    pick: (path: string) => {
      setFolder(path);
      setAsked(path);
      if (path === asked) void outlook.reload();
    },
    outlook: { ...outlook, data: seen, error: current ? outlook.error : undefined },
    looking: current && outlook.loading,
    obstacle: seen?.obstacle ?? null,
    branch,
    setBranch: setName,
    canLook: folder.trim() !== '' && !(current && outlook.loading),
    canTake: Boolean(seen && !seen.obstacle && branch.trim()),
    look: () => (current ? void outlook.reload() : setAsked(folder.trim())),
    take: () =>
      run('take', async () => {
        const body = { folder: seen!.path, branch: branch.trim() };
        const project = await addFrom('/takeover', body, (id) => workspace.projects.some((one) => one.id === id));
        await show(project);
        prepare(project);
      }),
    /** The repositories that are in the way can be projects as they are. */
    addInstead: (paths: string[]) =>
      run('add', async () => {
        const added = await add(paths);
        if (!added[0]) return;
        await show(added[0]);
        close();
      }),
    busy,
  };
}

/** Git names a repository inside of the project like a folder. */
const isFile = (file: FileChange) => !file.path.endsWith('/');

/** Everyone calls it this way, in every language. */
const FIRST_MESSAGE = 'Initial commit';

/** What to ignore, then what to commit, and what comes after it. */
export function useFirstCommit(project: Project) {
  const { t } = useI18n();
  const { busy, run } = useAction();
  const check = useSecretCheck();
  const base = `/projects/${project.id}`;
  const prepared = useResource(`first:${project.id}`, () => api.get<Preparation>(`${base}/first-commit`));
  const status = useResource(`first-status:${project.id}`, () => api.get<Status>(`${base}/status`), 0, sameContent);
  useChanged(project.id, prepared.reload);
  useChanged(project.id, status.reload);
  const [kept, setKept] = useState<ReadonlySet<string>>(new Set());
  const [decided, setDecided] = useState(false);
  const [message, setMessage] = useKept(`first:${project.id}`, FIRST_MESSAGE);

  const suggestions = prepared.data?.suggestions ?? [];
  const chosen = suggestions.filter((one) => !kept.has(one.name));
  const { files, loose } = useMemo(() => {
    const { staged = [], unstaged = [] } = status.data ?? {};
    const loose = unstaged.filter(isFile).map((file) => file.path);
    return { loose, files: [...new Set([...staged.map((file) => file.path), ...loose])].sort() };
  }, [status.data]);
  const step = status.data?.head ? 'done' : suggestions.length && !decided ? 'rules' : 'files';

  return {
    step: step as 'rules' | 'files' | 'done',
    loading: prepared.loading || status.loading,
    error: prepared.error ?? status.error,
    reload: () => Promise.all([prepared.reload(), status.reload()]),
    suggestions,
    isChosen: (one: Suggestion) => !kept.has(one.name),
    toggle: (one: Suggestion) => {
      const next = new Set(kept);
      if (!next.delete(one.name)) next.add(one.name);
      setKept(next);
    },
    chosen,
    skip: () => setDecided(true),
    ignore: () =>
      run({ name: 'ignore', project, operation: t('takeover.ignore', { count: chosen.length }) }, async () => {
        const old = prepared.data!.rules;
        const fresh = withRules(
          old,
          chosen.flatMap((one) => one.rules),
        );
        await api.put(`${base}/ignore`, { place: 'project', path: '.gitignore', old, new: fresh });
        await announce(project.id);
        setDecided(true);
      }),
    files,
    size: prepared.data?.size ?? 0,
    repositories: prepared.data?.repositories ?? [],
    message,
    setMessage,
    commit: () =>
      run({ name: 'commit', project, operation: t('takeover.commit', { number: files.length }) }, async () => {
        try {
          await api.post(`${base}/stage`, { paths: loose });
          const accepted = await check(project, { before: 'commit' });
          if (!accepted) return;
          await api.post(`${base}/commits`, { message, amend: false, accepted });
          setMessage(FIRST_MESSAGE);
        } finally {
          await announce(project.id);
        }
      }),
    busy,
  };
}
