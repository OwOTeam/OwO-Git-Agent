import {
  ArrowDownToLine,
  ArrowUpFromLine,
  Boxes,
  ChartPie,
  ChevronsDownUp,
  ChevronsUpDown,
  Copy,
  EyeOff,
  FolderOpen,
  FolderTree,
  KeyRound,
  ListTree,
  Package,
  Pencil,
  Pin,
  PinOff,
  Plus,
  RefreshCw,
  Settings2,
  SquareTerminal,
  Trash2,
  Unplug,
} from 'lucide-react';
import { useEffect, useRef, type MouseEvent } from 'react';
import { api, toApiError, type ApiError } from '../api/client';
import type { Submodule } from '../api/submodules';
import type { SyncKind } from '../api/transfers';
import type { Tree } from '../api/trees';
import type { Project, Status, Summary } from '../api/types';
import { useI18n } from '../i18n';
import { announce } from '../lib/changed';
import { toClipboard } from '../lib/clipboard';
import type { Group } from '../lib/filter';
import type { MenuEntry } from '../lib/menu';
import { useResource } from '../lib/useResource';
import { useMenu } from './menu';
import { useRemoveProject, type useClosedGroups } from './projects';
import { useFetchEach, useFetchOf, usePullOf } from './pull';
import { usePushOf } from './push';
import { useAction, useShell } from './shell';
import { switchPlaces, type Parts } from './sidebarMenus.places';
import { at, useVisitModule } from './submodules';
import { useSwitcher } from './switcher';
import { fetchableProjects, syncAvailability, syncSummary } from './syncAvailability';
import { useTools } from './tools';
import { useTransfers, type Ways } from './transfers';
import { useTransferWords } from './transferWords';
import { useFamily, useTreeActions } from './trees';

interface SidebarMenuProps extends ProjectMenuProps {
  folded: ReturnType<typeof useClosedGroups>;
  groups: Group[];
}

/** Menus for the rows and the headings of the project list. */
export function useSidebarMenus({ folded, groups, ...rest }: SidebarMenuProps) {
  const { t } = useI18n();
  const { open } = useMenu();
  const { ofProject, ofTree } = useProjectMenu(rest);
  const ofGroup = useGroupMenu({
    ...folded,
    summaries: rest.summaries,
    setAll: (closed) => folded.setClosed(closed ? groups.map((group) => group.name) : []),
  });
  return {
    project: (event: MouseEvent, project: Project) => open(event, project.name, ofProject(project)),
    tree: (event: MouseEvent, tree: Tree) => {
      const updated = readStatus(tree.project).then((status) => ofTree(tree, status), () => ofTree(tree, null));
      open(event, tree.project.name, ofTree(tree, undefined), updated);
    },
    group: (event: MouseEvent, { name, projects }: Group) =>
      open(event, name || t('sidebar.no_group'), ofGroup(name, projects)),
  };
}

interface ProjectMenuProps {
  onEdit: (project: Project) => void;
  onSelect: (id: string) => void;
  onChanged: () => Promise<void>;
  summaries: Map<string, Summary>;
}

const readStatus = (project: Project) => api.get<Status>(`/projects/${project.id}/status`);

/** For a project in the list, whether or not it is the one that is open. */
function useProjectMenu({ onEdit, onSelect, onChanged, summaries }: ProjectMenuProps) {
  const { t } = useI18n();
  const { notify, ask, changeProject } = useShell();
  const { run } = useAction();
  const tools = useTools();
  const { remove } = useRemoveProject(onChanged);
  const family = useFamily();
  const trees = useTreeActions();
  const words = useTransferWords();
  const fetchOf = useFetchOf();
  const take = usePullOf();
  const send = usePushOf();
  const save = (project: Project, change: Partial<Project>) => run({ name: 'save', project, operation: t('project.settings') }, () => changeProject(project, change));
  // The project is not always the one that is open, so the question names it.
  const go = {
    fetch: (project: Project, ways: Ways) => fetchOf(project, ways),
    pull: (project: Project, ways: Ways, { branch, upstream }: Pick<Status, 'branch' | 'upstream'>) => {
      const title = `${project.name}: ${t('sync.pull_title', { branch: branch ?? '' })}`;
      return take(project, branch ?? '', upstream ?? '', { ...ways, about: { title } });
    },
    push: (project: Project, ways: Ways, { branch }: Pick<Status, 'branch'>) => {
      const title = `${project.name}: ${t('sync.push_title', { branch: branch ?? '' })}`;
      return send(project, { ...ways, about: { title } });
    },
  };
  const contact = (project: Project, name: SyncKind, done: string, known?: Status | Summary): Promise<boolean> =>
    run({ name, project, operation: t(`sync.${name}`) }, async () => {
      try {
        const status = name === 'fetch' && known ? known : await readStatus(project);
        const reason = syncAvailability(t, status)[name];
        if (reason) {
          notify({ tone: 'info', title: reason });
          return;
        }
        const again = () => void contact(project, name, done);
        const fetch = () => void contact(project, 'fetch', t('sync.fetch_done'));
        const carried = await go[name](project, { again, fetch }, status);
        if (!carried) return;
        notify(words.success(carried.last, project.name) ?? { tone: 'ok', title: `${project.name}: ${done}` });
      } finally {
        announce(project.id);
      }
    });
  const move = async (project: Project) => {
    const answer = await ask({
      title: t('project.move_title', { project: project.name }),
      lines: [t('project.move_text')],
      input: { label: t('project.group'), value: project.group, optional: true },
      confirm: t('project.move'),
      easy: true,
    });
    if (answer) await save(project, { group: answer.text });
  };
  /** What works in any folder. */
  const inFolder = (project: Project, state: Status | Summary | null | undefined): MenuEntry[] => {
    const disabled = syncAvailability(t, state);
    return [
      {
        label: t('project.open_folder'),
        icon: FolderOpen,
        run: () => void run({ name: 'folder', project, operation: t('project.open_folder') }, () => api.post(`/projects/${project.id}/folder`)),
      },
      {
        label: t('terminal.open'),
        icon: SquareTerminal,
        run: () => {
          onSelect(project.id);
          tools.showTerminal(project, true);
        },
      },
      {
        label: t('project.copy_path'),
        icon: Copy,
        run: () =>
          void toClipboard(project.path).then(() => notify({ tone: 'ok', title: t('menu.copied') })),
      },
      null,
      {
        label: t('sync.fetch'), icon: RefreshCw, disabledReason: disabled.fetch,
        run: () => void contact(project, 'fetch', t('sync.fetch_done'), state ?? undefined),
      },
      {
        label: t('sync.pull'), icon: ArrowDownToLine, disabledReason: disabled.pull,
        run: () => void contact(project, 'pull', t('sync.pulled')),
      },
      {
        label: t('sync.push'), icon: ArrowUpFromLine, disabledReason: disabled.push,
        run: () => void contact(project, 'push', t('sync.pushed')),
      },
    ];
  };
  /** A submodule is always where its project is. */
  const place = (project: Project): MenuEntry[] => [
    {
      label: t(project.pinned ? 'project.unpin' : 'project.pin_short'),
      icon: project.pinned ? PinOff : Pin,
      run: () => void save(project, { pinned: !project.pinned }),
    },
    { label: t('project.move'), icon: ListTree, run: () => void move(project) },
  ];
  const manage = (project: Project): MenuEntry => ({
    label: t('trees.title'),
    icon: FolderTree,
    run: () => tools.open({ kind: 'trees', project }),
  });
  const ofProject = (project: Project): MenuEntry[] => [
    ...inFolder(project, syncSummary(summaries.get(project.id))),
    { label: t('remote.title'), icon: Unplug, run: () => tools.open({ kind: 'remotes', project }) },
    null,
    ...(family.around(project) ? [] : place(project)),
    manage(project),
    summaries.get(project.id)?.submodules
      ? { label: t('submodules.title'), icon: Boxes, run: () => tools.open({ kind: 'submodules', project }) }
      : { label: t('submodules.add'), icon: Plus, run: () => tools.open({ kind: 'new_submodule', project }) },
    { label: t('storage.title'), icon: ChartPie, run: () => tools.open({ kind: 'storage', project }) },
    { label: t('packages.title'), icon: Package, run: () => tools.open({ kind: 'packages', project }) },
    { label: t('leaks.title'), icon: KeyRound, run: () => tools.open({ kind: 'leaks', project }) },
    { label: t('ignore.title'), icon: EyeOff, run: () => tools.open({ kind: 'ignore', project }) },
    { label: t('project.settings'), icon: Settings2, run: () => onEdit(project) },
    null,
    { label: t('project.remove'), icon: Trash2, danger: true, run: () => void remove(project) },
  ];
  const ofTree = (tree: Tree, status: Status | null | undefined): MenuEntry[] => [
    ...inFolder(tree.project, status),
    null,
    manage(tree.project),
    {
      label: t('trees.remove'),
      icon: Trash2,
      danger: true,
      // What a task has made, it also takes away.
      disabled: tree.task,
      run: () => void trees.remove(family.home(tree.project), { ...tree.project, branch: tree.branch }),
    },
  ];
  return { ofProject, ofTree };
}

interface GroupMenuProps {
  toggle: (name: string) => void;
  isClosed: (name: string) => boolean;
  setAll: (closed: boolean) => void;
  summaries: Map<string, Summary>;
}

/** For a heading in the list and the projects below it. */
function useGroupMenu({ toggle, isClosed, setAll, summaries }: GroupMenuProps) {
  const { t } = useI18n();
  const { ask, notify, changeProject } = useShell();
  const { run } = useAction();
  const fetchEach = useFetchEach();
  const fetchAll = (projects: Project[]) =>
    run('fetch', async () => {
      const results = await fetchEach(projects);
      projects.forEach((project) => announce(project.id));
      const [failed, stopped] = [results.failed, results.stopped.length];
      if (failed.length) {
        const names = failed.map((project) => project.name).join('\n');
        notify({ tone: 'problem', title: t('group.fetch_failed', { count: failed.length }), detail: names });
      } else if (stopped === projects.length) {
        notify({ tone: 'info', title: t('transfer.stopped_fetch') });
      } else {
        notify({ tone: 'ok', title: t('group.fetched', { count: projects.length - stopped }) });
      }
    });
  const rename = async (name: string, projects: Project[]) => {
    const answer = await ask({
      title: t('group.rename_title'),
      lines: [t('group.rename_text', { count: projects.length })],
      input: { label: t('project.group'), value: name },
      confirm: t('git.rename'),
      easy: true,
    });
    if (!answer || answer.text === name) return;
    await run('rename', async () => {
      for (const project of projects) await changeProject(project, { group: answer.text });
    });
  };
  return (name: string, projects: Project[]): MenuEntry[] => {
    const { ready, reason } = fetchableProjects(t, projects, summaries);
    return [
      { label: t(isClosed(name) ? 'group.open' : 'group.close'), icon: ListTree, run: () => toggle(name) },
      { label: t('group.open_all'), icon: ChevronsUpDown, run: () => setAll(false) },
      { label: t('group.close_all'), icon: ChevronsDownUp, run: () => setAll(true) },
      null,
      { label: t('group.fetch'), icon: RefreshCw, disabledReason: reason, run: () => void fetchAll(ready) },
      { label: t('group.rename'), icon: Pencil, run: () => void rename(name, projects) },
    ];
  };
}

interface ExtraPlace {
  project: Project;
  checkHead: boolean;
}

/** Read one repository at a time, only while the switcher is open. Keep the rest if one fails. */
function useExtraPlaces(wanted: ExtraPlace[]) {
  const key = wanted.length ? JSON.stringify(wanted.map(({ project, checkHead }) => [project.id, checkHead])) : null;
  const current = useRef<AbortController | null>(null);
  useEffect(() => {
    return () => current.current?.abort();
  }, [key]);
  const list = useResource(key, async () => {
    current.current?.abort();
    const stop = new AbortController();
    current.current = stop;
    const result: Parts = [];
    const checked = new Map<string, Pick<Status, 'branch' | 'head'>>();
    let error: ApiError | undefined;
    for (const { project: parent, checkHead } of wanted) {
      try {
        // A missing branch in the quick list can also mean Git keeps its names in another format.
        if (checkHead) {
          const state = await api.get<Status>(`/projects/${parent.id}/status`, {}, {}, stop.signal);
          checked.set(parent.id, { branch: state.branch, head: state.head });
          if (!state.submodules) continue;
        }
        const modules = await api.get<Submodule[]>(at(parent), {}, {}, stop.signal);
        result.push({ parent, modules });
      } catch (reason) {
        if (stop.signal.aborted) break;
        error ??= toApiError(reason);
      }
    }
    return { result, checked, error };
  });
  return { ...list, error: list.error ?? list.data?.error };
}

/** Ctrl+K also reaches the folders below each project, even with its sidebar closed. */
export function useSidebarSwitch(projects: Project[], onSelect: (id: string) => void, onClose: () => void) {
  const { t } = useI18n();
  const family = useFamily();
  const { summaryOf } = useTransfers();
  const { visit } = useVisitModule(onSelect);
  const wanted: ExtraPlace[] = [];
  for (const project of projects) {
    const modules = summaryOf(project.id)?.submodules;
    if (modules) wanted.push({ project, checkHead: false });
    for (const tree of family.of(project)) {
      // A linked worktree may declare modules that the main branch does not have.
      wanted.push({ project: tree.project, checkHead: !tree.branch });
    }
  }
  const parts = useExtraPlaces(wanted);
  const places = switchPlaces(projects, family, summaryOf, parts.data?.result ?? [], parts.data?.checked);
  const select = (id: string) => {
    const place = places.get(id);
    if (place?.add && place.parent) void visit(place.parent, place.add);
    else onSelect(id);
  };
  const state = useSwitcher(Array.from(places.values(), (place) => place.project), select, onClose);
  const hits = state.hits.map((hit) => {
    const place = places.get(hit.id);
    const branch = place?.branch;
    const owner = place?.kind && place.parent && t(`switcher.${place.kind}`, { project: place.parent.name });
    const detached = branch === null && t('branch.detached');
    const unknown = place && branch === undefined && t('switcher.unconfirmed');
    const info = [owner, detached, detached && place?.head?.slice(0, 8), unknown].filter(Boolean).join(' · ');
    return { ...hit, branch, info, unlisted: Boolean(place?.add) };
  });
  return { ...state, hits, parts };
}
