import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from 'react';
import { api, toApiError } from '../api/client';
import { rehearsed } from '../api/forecast';
import type { Part } from '../api/submodules';
import type { Farewell, Oblivion, Tree, TreeSize, TreeStart, TreeView } from '../api/trees';
import type { Branch, Elsewhere, Project } from '../api/types';
import { useI18n, type Translate } from '../i18n';
import { announce, useChanged } from '../lib/changed';
import { inFolder } from '../lib/folders';
import { sameContent, useResource } from '../lib/useResource';
import { addToOpen } from './adding';
import { useAction, useShell, type Question } from './shell';
import { describeLoss } from '../lib/submodules';
import { useTools } from './tools';

/** Where a folder is. The id is only known for what is on the list. */
type Place = { id: string; path: string };

interface Family {
  /** Further folders of this project, or of the one that this folder belongs to. */
  of: (project: Project) => Tree[];
  /** The project a folder belongs to. A project belongs to itself. */
  home: (project: Project) => Project;
  isTree: (project: Project) => boolean;
  /** The project on the list that this one is a submodule of. */
  around: (project: Project) => Project | undefined;
  /** It is on the list, by itself or below its project. */
  has: (id: string) => boolean;
  /** The project or the folder that is shown. */
  open: Project | undefined;
  /** Shows a folder. One that is not on the list yet is added. */
  go: (place: Place) => Promise<void>;
}

const Context = createContext<Family | null>(null);

export function useFamily(): Family {
  const value = useContext(Context);
  if (!value) throw new Error('FamilyProvider is missing');
  return value;
}

interface Props {
  projects: Project[];
  trees: Tree[];
  parts: Part[];
  open: Project | undefined;
  select: (id: string) => void;
  children: ReactNode;
}

/** Knows which folders belong together. */
export function FamilyProvider({ projects, trees, parts, open, select, children }: Props) {
  const { fail, reloadProjects } = useShell();
  const value = useMemo<Family>(() => {
    const parent = (project: Project) => trees.find((tree) => tree.project.id === project.id)?.parent ?? project.id;
    const has = (id: string) => projects.some((one) => one.id === id) || trees.some((tree) => tree.project.id === id);
    return {
      has,
      around: (project) => {
        const part = parts.find((one) => one.project === parent(project));
        return part && projects.find((one) => one.id === part.parent);
      },
      open,
      of: (project) => trees.filter((tree) => tree.parent === parent(project)),
      home: (project) => projects.find((one) => one.id === parent(project)) ?? project,
      isTree: (project) => parent(project) !== project.id,
      go: async ({ id, path }) => {
        try {
          if (has(id)) return select(id);
          const added = await addToOpen(path);
          await reloadProjects();
          select(added.id);
        } catch (error) {
          fail(error);
        }
      },
    };
  }, [projects, trees, parts, open, select, fail, reloadProjects]);
  return <Context value={value}>{children}</Context>;
}

/** Names that a question can show without becoming endless. */
const MOST_NAMES = 100;

/** `more`: there are further ones that nobody has counted. */
export function listed(t: Translate, all: string[], more = false): string[] {
  const rest = all.length - MOST_NAMES;
  if (rest <= 0) return more ? [...all, '…'] : all;
  return [...all.slice(0, MOST_NAMES), t('trees.more_names', { count: rest })];
}

/** Somebody else changes the folder all the time. Then it is better to stop and say so. */
const TRIES = 4;

/** What can be done with a further folder, wherever it is shown. `home` is the project it belongs to. */
export function useTreeActions() {
  const { t } = useI18n();
  const { ask, confirm, notify, reloadProjects } = useShell();
  const family = useFamily();
  const { busy, run } = useAction();
  const base = (home: Project) => `/projects/${home.id}/trees`;

  const changed = (home: Project) => Promise.all([reloadProjects(), announce(home.id)]);
  const names = (all: string[], more = false) => listed(t, all, more);
  const question = (tree: TreePlace, look: Farewell): Question => {
    const groups = [
      { title: t('trees.lose_changes'), items: names(look.changes) },
      {
        title: t('trees.lose_commits'),
        items: names(
          look.commits.map((commit) => `${commit.id.slice(0, 8)} ${commit.subject}`),
          look.more_commits,
        ),
      },
      { title: t('trees.lose_ignored'), items: names(look.ignored, look.more_ignored) },
      { title: t('trees.lose_submodules'), items: names(look.submodules.map((one) => describeLoss(t, one))) },
      { title: t('trees.lose_repositories'), items: names(look.repositories) },
    ];
    return {
      title: t('trees.remove_title', { name: tree.name }),
      lines: [
        tree.branch ? t('trees.remove_text', { branch: tree.branch }) : t('trees.remove_text_detached'),
        ...(look.operation ? [t('trees.remove_unfinished')] : []),
      ],
      items: [tree.path],
      groups: groups.filter((group) => group.items.length > 0),
      confirm: t('trees.remove'),
      danger: true,
    };
  };
  /** Says first what would be gone. If that changes meanwhile, it asks again. */
  const remove = (home: Project, tree: TreePlace) =>
    run({ name: `remove:${tree.id}`, project: home, operation: t('trees.remove_action', { name: tree.name }) }, async () => {
      for (let round = 1; ; round++) {
        const look = await api.get<Farewell>(`${base(home)}/${tree.id}/farewell`);
        if (!(await confirm(question(tree, look)))) return;
        // Nobody can look at a folder that is gone.
        if (family.open?.id === tree.id) await family.go(home);
        try {
          await api.post(`${base(home)}/${tree.id}/delete`, {}, rehearsed(look.seen));
          break;
        } catch (reason) {
          if (toApiError(reason).code !== 'git_state_changed' || round === TRIES) throw reason;
        }
      }
      await changed(home);
      notify({ tone: 'ok', title: t('trees.removed', { name: tree.name }) });
    });
  const lock = (home: Project, tree: TreePlace) =>
    run({ name: `lock:${tree.id}`, project: home, operation: t('trees.lock') }, async () => {
      const answer = await ask({
        title: t('trees.lock_title', { name: tree.name }),
        lines: [t('trees.lock_text')],
        input: { label: t('trees.lock_reason'), value: '', placeholder: t('trees.lock_example'), optional: true },
        confirm: t('trees.lock'),
        easy: true,
      });
      if (!answer) return;
      await api.put(`${base(home)}/${tree.id}/lock`, { reason: answer.text });
      await changed(home);
    });
  const unlock = (home: Project, tree: TreePlace) =>
    run({ name: `lock:${tree.id}`, project: home, operation: t('trees.unlock') }, async () => {
      await api.put(`${base(home)}/${tree.id}/lock`, { reason: null });
      await changed(home);
    });
  /** Only takes the entries out of the records of Git. The history of submodules can be in there. */
  const forget = (home: Project, gone: TreePlace[]) =>
    run({ name: 'forget', project: home, operation: t('trees.forget') }, async () => {
      for (let round = 1; ; round++) {
        const look = await api.post<Oblivion>(`${base(home)}/forget/look`, { trees: gone.map((tree) => tree.id) });
        const meant = gone.filter((tree) => look.trees.includes(tree.id));
        // They came back meanwhile.
        if (!meant.length) return void (await changed(home));
        const lost = names(look.submodules.map((one) => describeLoss(t, one)));
        const agreed = await confirm({
          title: t('trees.forget_title', { count: meant.length }),
          lines: [t(lost.length ? 'trees.forget_lost' : 'trees.forget_text')],
          items: meant.map((tree) => tree.path),
          groups: lost.length ? [{ title: t('trees.lose_submodules'), items: lost }] : [],
          confirm: t('trees.forget'),
          danger: true,
        });
        if (!agreed) return;
        try {
          await api.post(`${base(home)}/forget`, { trees: look.trees }, rehearsed(look.seen));
          break;
        } catch (reason) {
          if (toApiError(reason).code !== 'git_state_changed' || round === TRIES) throw reason;
        }
      }
      await changed(home);
      notify({ tone: 'ok', title: t('trees.forgotten') });
    });
  return { busy, remove, lock, unlock, forget };
}

export type TreePlace = Pick<TreeView, 'id' | 'path' | 'name' | 'branch'>;

/** All folders of a repository, and how much room they take up. */
export function useTrees(project: Project) {
  const actions = useTreeActions();
  const home = useFamily().home(project);
  const base = `/projects/${home.id}/trees`;
  const list = useResource(`trees:${home.id}`, () => api.get<TreeView[]>(base), 15_000, sameContent);
  useChanged(null, list.reload);
  const trees = list.data;
  const [sizes, setSizes] = useState<Record<string, TreeSize>>({});
  const wanted = (trees ?? []).filter((tree) => !tree.missing).map((tree) => tree.id);
  const key = wanted.join(' ');
  // Going through all files is work for the disk, so it is one after another.
  useEffect(() => {
    const stop = new AbortController();
    const count = async () => {
      for (const id of key.split(' ').filter(Boolean)) {
        try {
          const size = await api.get<TreeSize>(`${base}/${id}/size`, {}, {}, stop.signal);
          setSizes((known) => ({ ...known, [id]: size }));
        } catch {
          // Without a size, the folder is still there and can be used.
          if (stop.signal.aborted) return;
        }
      }
    };
    void count();
    return () => stop.abort();
  }, [base, key]);
  return { ...actions, home, list, trees, sizes, gone: (trees ?? []).filter((tree) => tree.missing) };
}

/** Leads to the folder in which a branch is open. If that is gone, to where Git can be told to forget it. */
export function useElsewhere(project: Project) {
  const { t } = useI18n();
  const { go } = useFamily();
  const tools = useTools();
  return (branch: string, { id, path, missing }: Elsewhere) => ({
    text: t(missing ? 'trees.elsewhere_gone' : 'trees.elsewhere', { branch, folder: path }),
    label: t(missing ? 'trees.manage' : 'trees.go'),
    run: () => (missing ? tools.open({ kind: 'trees', project }) : void go({ id, path })),
  });
}

/** A new folder for a branch or a commit. */
export function useNewTree(project: Project, first: TreeStart | undefined, onDone: () => void) {
  const { t } = useI18n();
  const { notify, reloadProjects } = useShell();
  const family = useFamily();
  const { busy, run } = useAction();
  const base = `/projects/${family.home(project).id}`;
  const branches = useResource(`tree-branches:${project.id}`, () => api.get<Branch[]>(`/projects/${project.id}/branches`));
  const [of, setOf] = useState<TreeStart['of']>(first?.of ?? 'branch');
  const [chosen, setChosen] = useState(first?.of === 'branch' ? first.name : '');
  const [name, setName] = useState(first?.of === 'new' ? first.name : '');
  const [start, setStart] = useState(first?.of === 'new' ? (first.start ?? '') : '');
  const [commit, setCommit] = useState(first?.of === 'commit' ? first.commit : '');
  const [own, setOwn] = useState<string | null>(null);
  const [suggested, setSuggested] = useState('');

  const all = branches.data ?? [];
  const local = new Set(all.filter((branch) => !branch.remote).map((branch) => branch.name));
  const short = (branch: Branch) => (branch.remote ? branch.name.slice(branch.name.indexOf('/') + 1) : branch.name);
  // A remote branch that is already here would be the same one again.
  const choices = all.filter((branch) => !branch.current && !(branch.remote && local.has(short(branch))));
  const branch = choices.find((one) => one.name === chosen);
  const wanted = { branch: branch && !branch.elsewhere ? short(branch) : '', new: name.trim(), commit: commit.trim().slice(0, 8) }[of];

  const suggest = useCallback(
    (branch: string) => api.get<{ folder: string }>(`${base}/trees/suggestion`, { branch }),
    [base],
  );
  useEffect(() => {
    if (!wanted) return;
    let over = false;
    // While somebody types, only the last name counts.
    const timer = setTimeout(() => {
      suggest(wanted).then(
        ({ folder }) => over || setSuggested(folder),
        // The field is there anyway, and can be filled by hand.
        () => {},
      );
    }, 150);
    return () => {
      over = true;
      clearTimeout(timer);
    };
  }, [wanted, suggest]);

  const folder = own ?? (wanted ? suggested : '');
  const what = (): TreeStart => {
    if (of === 'new') return { of, name: name.trim(), start: start || null };
    if (of === 'commit') return { of, commit: commit.trim() };
    return { of, name: branch!.name, remote: branch!.remote };
  };
  return {
    of,
    setOf,
    branches,
    choices,
    branch,
    setBranch: setChosen,
    name,
    setName,
    start,
    setStart,
    /** Where a new branch can begin. */
    starts: all,
    commit,
    setCommit,
    folder,
    setFolder: setOwn,
    /** Picked in the window of the system, which only shows folders that are there. The new one goes into it. */
    putInto: (place: string) => setOwn(inFolder(place, folder)),
    ready: wanted !== '' && folder.trim() !== '',
    create: () =>
      run({ name: 'create', project, operation: t('trees.new') }, async () => {
        const made = await api.post<Project>(`${base}/trees`, { folder: folder.trim(), start: what() });
        await Promise.all([reloadProjects(), announce(project.id)]);
        onDone();
        await family.go(made);
        notify({ tone: 'ok', title: t('trees.made', { name: made.name }), detail: made.path });
      }),
    busy,
  };
}
