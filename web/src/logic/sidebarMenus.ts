import {
  ArrowDownToLine,
  ArrowUpFromLine,
  Boxes,
  ChartPie,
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
  RefreshCw,
  Settings2,
  SquareTerminal,
  Trash2,
  Unplug,
} from 'lucide-react';
import type { MouseEvent } from 'react';
import { api } from '../api/client';
import type { SyncKind } from '../api/transfers';
import type { Tree } from '../api/trees';
import type { Project, Status, Summary } from '../api/types';
import { useI18n } from '../i18n';
import { announce } from '../lib/changed';
import { toClipboard } from '../lib/clipboard';
import type { Group } from '../lib/filter';
import type { MenuEntry } from '../lib/menu';
import { useMenu } from './menu';
import { useRemoveProject, type useClosedGroups } from './projects';
import { useFetchEach, useFetchOf, usePullOf } from './pull';
import { usePushOf } from './push';
import { useAction, useShell } from './shell';
import { fetchableProjects, syncAvailability, syncSummary } from './syncAvailability';
import { useTools } from './tools';
import type { Ways } from './transfers';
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
  const save = (project: Project, change: Partial<Project>) => run('save', () => changeProject(project, change));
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
    run(name, async () => {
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
        run: () => void run('folder', () => api.post(`/projects/${project.id}/folder`)),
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
      : { label: t('submodules.add'), icon: Boxes, run: () => tools.open({ kind: 'new_submodule', project }) },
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
      { label: t('group.open_all'), run: () => setAll(false) },
      { label: t('group.close_all'), run: () => setAll(true) },
      null,
      { label: t('group.fetch'), icon: RefreshCw, disabledReason: reason, run: () => void fetchAll(ready) },
      { label: t('group.rename'), icon: Pencil, run: () => void rename(name, projects) },
    ];
  };
}
