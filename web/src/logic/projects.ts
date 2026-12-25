import { useState } from 'react';
import { api, ApiError } from '../api/client';
import type { Candidate, Project, Summary } from '../api/types';
import { useI18n, type Translate } from '../i18n';
import { useAction, useShell } from './shell';

/** Adds one folder, everything below a folder, or the Sublime Merge list. */
export function useAddProjects(onAdded: (projects: Project[]) => void) {
  const { t, explain } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const [folder, setFolder] = useState('');
  const [found, setFound] = useState<Candidate[] | null>(null);
  const [chosen, setChosen] = useState<Set<string>>(new Set());
  /** Searched without a result, so it may become a repository itself. */
  const [empty, setEmpty] = useState<string | null>(null);

  const show = (candidates: Candidate[], searched?: string) => {
    setEmpty(!candidates.length && searched ? searched : null);
    setFound(candidates);
    setChosen(new Set(candidates.filter((item) => !item.added).map((item) => item.path)));
  };
  const add = () =>
    run('add', async () => {
      const results = await api.post<{ path: string; repo: Project | null; error: string | null }[]>('/projects', {
        paths: [...chosen],
      });
      const added = results.flatMap((result) => result.repo ?? []);
      const failed = results.flatMap(({ path, error }) => (error ? `${path}: ${explain(new ApiError(error))}` : []));
      if (failed.length) {
        notify({ tone: 'problem', title: t('add.failed', { count: failed.length }), detail: failed.join('\n') });
      }
      if (added.length) onAdded(added);
    });
  return {
    folder,
    setFolder,
    found,
    empty,
    chosen,
    toggle: (path: string) => {
      const next = new Set(chosen);
      if (!next.delete(path)) next.add(path);
      setChosen(next);
    },
    scan: () =>
      run('scan', async () => {
        const searched = folder.trim();
        show(await api.post('/discover/folder', { folder: searched }), searched);
      }),
    importSublime: () => run('sublime', async () => show(await api.get('/discover/sublime-merge'))),
    add,
    busy,
  };
}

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
    await run('remove', async () => {
      const removed = await api.remove<Project>(`/projects/${project.id}`);
      await onChanged();
      onDone?.();
      notify({
        tone: 'ok',
        title: t('project.removed', { project: project.name }),
        action: {
          label: t('common.undo'),
          run: () => void api.post('/projects/restore', removed).then(onChanged).catch(fail),
        },
      });
    });
  };
  return { remove, busy };
}

/** Name, group, pin and AI permission of a project. */
export function useProjectSettings(project: Project, onChanged: () => Promise<void>, onClose: () => void) {
  const { busy, run } = useAction();
  const removal = useRemoveProject(onChanged, onClose);
  const { changeProject } = useShell();
  // Only what was changed here is saved. Another window may have changed the
  // rest, for example taken a permission back.
  const [changes, setChanges] = useState<Partial<Project>>({});
  const [opened] = useState(project);
  const draft = { ...opened, ...changes };

  const save = () =>
    run('save', async () => {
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
    openFolder: () => run('folder', () => api.post(`/projects/${project.id}/folder`)),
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
