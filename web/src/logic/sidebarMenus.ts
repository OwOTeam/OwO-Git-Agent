import {
  ArrowDownToLine,
  ArrowUpFromLine,
  ChartPie,
  Copy,
  EyeOff,
  FolderOpen,
  KeyRound,
  ListTree,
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
import type { Project, Status } from '../api/types';
import { useI18n } from '../i18n';
import { announce } from '../lib/changed';
import type { Group } from '../lib/filter';
import type { MenuEntry } from '../lib/menu';
import { useMenu } from './menu';
import { useRemoveProject, type useClosedGroups } from './projects';
import { usePullOf } from './pull';
import { usePushOf } from './push';
import { useAction, useShell } from './shell';
import { useTools } from './tools';

interface SidebarMenuProps extends ProjectMenuProps {
  folded: ReturnType<typeof useClosedGroups>;
  groups: Group[];
}

/** Menus for the rows and the headings of the project list. */
export function useSidebarMenus({ folded, groups, ...rest }: SidebarMenuProps) {
  const { t } = useI18n();
  const { open } = useMenu();
  const ofProject = useProjectMenu(rest);
  const ofGroup = useGroupMenu({
    onChanged: rest.onChanged,
    ...folded,
    setAll: (closed) => folded.setClosed(closed ? groups.map((group) => group.name) : []),
  });
  return {
    project: (event: MouseEvent, project: Project) => open(event, project.name, ofProject(project)),
    group: (event: MouseEvent, { name, projects }: Group) =>
      open(event, name || t('sidebar.no_group'), ofGroup(name, projects)),
  };
}

interface ProjectMenuProps {
  onEdit: (project: Project) => void;
  onSelect: (id: string) => void;
  onChanged: () => Promise<void>;
}

/** For a project in the list, whether or not it is the one that is open. */
function useProjectMenu({ onEdit, onSelect, onChanged }: ProjectMenuProps) {
  const { t } = useI18n();
  const { notify, ask } = useShell();
  const { run } = useAction();
  const tools = useTools();
  const { remove } = useRemoveProject(onChanged);
  const take = usePullOf();
  const send = usePushOf();
  const save = (project: Project, change: Partial<Project>) =>
    run('save', async () => {
      await api.put(`/projects/${project.id}`, { ...project, ...change });
      await onChanged();
    });
  // The project is not always the one that is open, so the question names it.
  const go = {
    fetch: (project: Project) => api.post(`/projects/${project.id}/fetch`).then(() => true),
    pull: async (project: Project) => {
      const { branch, upstream } = await api.get<Status>(`/projects/${project.id}/status`);
      const title = `${project.name}: ${t('sync.pull_title', { branch: branch ?? '' })}`;
      return take(project, branch ?? '', upstream ?? '', { title });
    },
    push: async (project: Project) => {
      const { branch } = await api.get<Status>(`/projects/${project.id}/status`);
      return send(project, { about: { title: `${project.name}: ${t('sync.push_title', { branch: branch ?? '' })}` } });
    },
  };
  const contact = (project: Project, name: 'fetch' | 'pull' | 'push', done: string) =>
    run(name, async () => {
      try {
        if (await go[name](project)) notify({ tone: 'ok', title: `${project.name}: ${done}` });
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
  const entries = (project: Project): MenuEntry[] => [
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
        void navigator.clipboard.writeText(project.path).then(() => notify({ tone: 'ok', title: t('menu.copied') })),
    },
    null,
    { label: t('sync.fetch'), icon: RefreshCw, run: () => void contact(project, 'fetch', t('sync.fetch_done')) },
    { label: t('sync.pull'), icon: ArrowDownToLine, run: () => void contact(project, 'pull', t('sync.pulled')) },
    { label: t('sync.push'), icon: ArrowUpFromLine, run: () => void contact(project, 'push', t('sync.pushed')) },
    { label: t('remote.title'), icon: Unplug, run: () => tools.open({ kind: 'remotes', project }) },
    null,
    {
      label: t(project.pinned ? 'project.unpin' : 'project.pin_short'),
      icon: project.pinned ? PinOff : Pin,
      run: () => void save(project, { pinned: !project.pinned }),
    },
    { label: t('project.move'), icon: ListTree, run: () => void move(project) },
    { label: t('storage.title'), icon: ChartPie, run: () => tools.open({ kind: 'storage', project }) },
    { label: t('leaks.title'), icon: KeyRound, run: () => tools.open({ kind: 'leaks', project }) },
    { label: t('ignore.title'), icon: EyeOff, run: () => tools.open({ kind: 'ignore', project }) },
    { label: t('project.settings'), icon: Settings2, run: () => onEdit(project) },
    null,
    { label: t('project.remove'), icon: Trash2, danger: true, run: () => void remove(project) },
  ];
  return entries;
}

interface GroupMenuProps {
  onChanged: () => Promise<void>;
  toggle: (name: string) => void;
  isClosed: (name: string) => boolean;
  setAll: (closed: boolean) => void;
}

/** For a heading in the list and the projects below it. */
function useGroupMenu({ onChanged, toggle, isClosed, setAll }: GroupMenuProps) {
  const { t } = useI18n();
  const { ask, notify } = useShell();
  const { run } = useAction();
  const fetchAll = (projects: Project[]) =>
    run('fetch', async () => {
      const results = await Promise.allSettled(projects.map((project) => api.post(`/projects/${project.id}/fetch`)));
      projects.forEach((project) => announce(project.id));
      const failed = projects.filter((_, at) => results[at]?.status === 'rejected');
      if (failed.length) {
        const names = failed.map((project) => project.name).join('\n');
        notify({ tone: 'problem', title: t('group.fetch_failed', { count: failed.length }), detail: names });
      } else {
        notify({ tone: 'ok', title: t('group.fetched', { count: projects.length }) });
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
      for (const project of projects) {
        await api.put(`/projects/${project.id}`, { ...project, group: answer.text });
      }
      await onChanged();
    });
  };
  return (name: string, projects: Project[]): MenuEntry[] => [
    { label: t(isClosed(name) ? 'group.open' : 'group.close'), icon: ListTree, run: () => toggle(name) },
    { label: t('group.open_all'), run: () => setAll(false) },
    { label: t('group.close_all'), run: () => setAll(true) },
    null,
    { label: t('group.fetch'), icon: RefreshCw, run: () => void fetchAll(projects) },
    { label: t('group.rename'), icon: Pencil, run: () => void rename(name, projects) },
  ];
}
