import { useRef, useState } from 'react';
import { api } from '../api/client';
import type { Candidate, Project, SublimeProjects, Summary } from '../api/types';
import { useI18n, type Translate } from '../i18n';
import { useAdding } from './adding';
import { useAction, useShell } from './shell';
import { useFamily } from './trees';

/** Only these paths can be sent by "Select all", even when some have just been added. */
export function newPaths(found: Candidate[]) {
  return new Set(found.filter((item) => !item.added).map((item) => item.path));
}

/** Group by the parent once, keeping the original path for selection and for adding. */
export function projectFolders(found: Candidate[]) {
  const folders = new Map<string, (Candidate & { name: string })[]>();
  for (const item of found) {
    // A backslash can be part of a name on Unix.
    const path = item.path.replace(item.path.startsWith('/') ? /\/+$/ : /[\\/]+$/, '');
    const slash = path.startsWith('/') ? path.lastIndexOf('/') : Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'));
    const name = path.slice(slash + 1);
    const folder = path.slice(0, slash + 1);
    const list = folders.get(folder) ?? [];
    list.push({ ...item, name: name || item.path });
    folders.set(folder, list);
  }
  return [...folders];
}

/** A typed folder must be searched before the guide offers to go on. */
export function projectStep(folder: string, found: Candidate[] | null, hasProjects: boolean) {
  if (found?.length) return found.some((item) => !item.added) ? 'add' : 'next';
  if (folder.trim()) return 'find';
  return hasProjects ? 'next' : 'later';
}

/** Adds one folder, everything below a folder, or the Sublime Merge list. */
export function useAddProjects(onAdded: (projects: Project[]) => void) {
  const { busy, run } = useAction();
  // A project that is there already is shown in the same way as a new one.
  const add = useAdding((project) => onAdded([project]));
  const [folder, changeFolder] = useState('');
  const [found, setFound] = useState<Candidate[] | null>(null);
  const [chosen, setChosen] = useState<Set<string>>(new Set());
  /** Searched without a result, so it may become a repository itself. */
  const [empty, setEmpty] = useState<string | null>(null);
  /** On the list of Sublime Merge, but without a folder that can be opened now. */
  const [missing, setMissing] = useState(0);
  const searches = useRef(0);

  const setFolder = (path: string) => {
    changeFolder(path);
    if (path.trim() === folder.trim()) return;
    // The old results no longer match, including any still on their way.
    searches.current++;
    setFound(null);
    setEmpty(null);
    setMissing(0);
    setChosen(new Set());
  };

  /** Only the last search counts: one before it can take longer, or fail later. */
  const search = async (look: () => Promise<{ projects: Candidate[]; missing?: number; searched?: string }>) => {
    const turn = ++searches.current;
    try {
      const { projects, ...rest } = await look();
      if (turn === searches.current) await show(projects, rest);
    } catch (error) {
      if (turn === searches.current) throw error;
    }
  };
  const show = async (candidates: Candidate[], { missing = 0, searched }: { missing?: number; searched?: string }) => {
    setMissing(missing);
    setEmpty(!candidates.length && searched ? searched : null);
    setFound(candidates);
    setChosen(newPaths(candidates));
    // Whoever names a single project wants to add it, and there is nothing to choose.
    const [only] = candidates;
    if (candidates.length === 1 && only?.added) await add([only.path]);
  };
  const scan = (named = folder) =>
    run('scan', async () => {
      const searched = named.trim();
      await search(async () => ({ projects: await api.post<Candidate[]>('/discover/folder', { folder: searched }), searched }));
    });
  const fresh = found?.filter((item) => !item.added).length ?? 0;

  return {
    folder,
    setFolder,
    found,
    /** How many of them can be added. */
    fresh,
    /** For the list: without anything to tick, the keyboard needs the list itself to scroll it. */
    listFocus: fresh ? undefined : 0,
    empty,
    missing,
    chosen,
    selectAll: () => setChosen(newPaths(found ?? [])),
    clear: () => setChosen(new Set()),
    toggle: (path: string) => {
      const next = new Set(chosen);
      if (!next.delete(path)) next.add(path);
      setChosen(next);
    },
    scan: () => scan(),
    /** Picked in the window of the system, so it is complete and can be searched at once. */
    pick: (path: string) => {
      setFolder(path);
      void scan(path);
    },
    importSublime: () => run('sublime', () => search(() => api.get<SublimeProjects>('/discover/sublime-merge'))),
    add: () =>
      run('add', async () => {
        const added = await add([...chosen], (paths) => {
          // The guide stays open, and must not offer them a second time.
          setFound((old) => old?.map((item) => (paths.includes(item.path) ? { ...item, added: true } : item)) ?? null);
          setChosen((old) => new Set([...old].filter((path) => !paths.includes(path))));
        });
        if (added.length) onAdded(added);
      }),
    busy,
  };
}

export type AddProjects = ReturnType<typeof useAddProjects>;

/** The way off the list, from the settings of a project or from its menu. */
export function useRemoveProject(onChanged: () => Promise<void>, onDone?: () => void) {
  const { t } = useI18n();
  const { confirm, notify, fail } = useShell();
  const { busy, run } = useAction();
  // Losing a project by a stray click is the reason this program exists: ask
  // first, say what stays, and offer a way back.
  const remove = async (project: Project) => {
    const agreed = await confirm({
      title: t('project.remove_title', { project: project.name }),
      lines: [t('project.remove_text')],
      items: [project.path],
      confirm: t('project.remove'),
      danger: true,
    });
    if (!agreed) return;
    await run({ name: 'remove', project, operation: t('project.remove') }, async () => {
      const removed = await api.remove<Project>(`/projects/${project.id}`);
      await onChanged();
      onDone?.();
      notify({
        tone: 'ok',
        title: t('project.removed', { project: project.name }),
        action: {
          label: t('common.undo'),
          run: () => void api.post('/projects/restore', removed).then(onChanged).catch((error) => fail(error, undefined, { project: project.name, operation: t('common.undo') })),
        },
      });
    });
  };
  return { remove, busy };
}

/** Name, group, pin and AI permission of a project. */
export function useProjectSettings(project: Project, onChanged: () => Promise<void>, onClose: () => void) {
  const { busy, run } = useAction();
  const { t } = useI18n();
  const removal = useRemoveProject(onChanged, onClose);
  const { changeProject } = useShell();
  // Only what was changed here is saved. Another window may have changed the
  // rest, for example taken a permission back.
  const [changes, setChanges] = useState<Partial<Project>>({});
  const [opened] = useState(project);
  // Follow permissions changed in another window until this form makes its own choice.
  const { ai_policy, agent_policy } = useFamily().home(project);
  const draft = { ...opened, ai_policy, agent_policy, ...changes };

  const save = () =>
    run({ name: 'save', project, operation: t('project.settings') }, async () => {
      const tidy = { ...changes };
      if (tidy.name !== undefined) tidy.name = tidy.name.trim();
      if (tidy.group !== undefined) tidy.group = tidy.group.trim();
      await changeProject(project, tidy);
      onClose();
    });
  return {
    draft,
    change: (part: Partial<Project>) => setChanges({ ...changes, ...part }),
    valid: draft.name.trim() !== '',
    save,
    remove: () => removal.remove(project),
    openFolder: () => run({ name: 'folder', project, operation: t('project.open_folder') }, () => api.post(`/projects/${project.id}/folder`)),
    busy: busy ?? removal.busy,
  };
}

/** The second line of a project in the list. `around`: the one it is a submodule of. */
export function describeRow(summary: Summary | undefined, around: Project | undefined, t: Translate): string {
  const state = summary && describeSummary(summary, t);
  // Its project comes first: a narrow row does not show all of it.
  return [around && t('submodules.part_of', { project: around.name }), state].filter(Boolean).join(' · ');
}

export function describeSummary(summary: Summary, t: Translate): string {
  if (summary.error) return t(`error.${summary.error}`);
  if (summary.operation) return t(`operation.${summary.operation}`);
  return summary.branch ?? t('branch.detached');
}

const CLOSED_KEY = 'owo-closed-groups';

function readClosed(): string[] {
  try {
    return JSON.parse(localStorage.getItem(CLOSED_KEY) ?? '[]');
  } catch {
    // Damaged by hand or by another version: all groups open is a good start.
    return [];
  }
}

/** Groups the user folded up stay that way. */
export function useClosedGroups() {
  const [closed, setClosed] = useState(readClosed);
  const change = (next: string[]) => {
    setClosed(next);
    localStorage.setItem(CLOSED_KEY, JSON.stringify(next));
  };
  return {
    isClosed: (name: string) => closed.includes(name),
    toggle: (name: string) =>
      change(closed.includes(name) ? closed.filter((other) => other !== name) : [...closed, name]),
    /** Closes exactly these. */
    setClosed: change,
  };
}

const TREE_KEY = 'owo-files';

/** Whether the files of the project are unfolded below the list of projects. */
export function useTreeOpen() {
  const [open, setOpen] = useState(localStorage.getItem(TREE_KEY) !== 'closed');
  return {
    open,
    toggle: () => {
      localStorage.setItem(TREE_KEY, open ? 'closed' : 'open');
      setOpen(!open);
    },
  };
}
