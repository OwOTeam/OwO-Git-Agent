import { useMemo } from 'react';
import { api } from '../api/client';
import type { FileChange, FileDiff, Hunk, Project, Status } from '../api/types';
import { useI18n, type Translate } from '../i18n';
import { useChanged } from '../lib/changed';
import { sameContent, useResource } from '../lib/useResource';
import { useFolds } from '../lib/folds';
import { canStage } from '../lib/submodules';
import { countAt, countInside, filesIn } from '../lib/tree';
import { useFilesView, useFolders, usePathMatches, useSearchFolds } from './changedTree';
import type { useChanges } from './changes';
import { useFileMenu } from './menus';

type Changes = ReturnType<typeof useChanges>;
type PartId = 'unstaged' | 'staged';

/** One of the two lists: what it holds, how much of it is shown, and what can be done with it. */
function usePart(project: Project, status: Status, changes: Changes, id: PartId, query: string) {
  const { t } = useI18n();
  const files = usePathMatches(status[id], query);
  const { selection, stage, unstage, discard, fixed } = changes;
  const isStaged = id === 'staged';
  const selected = selection && selection.staged === isStaged ? selection.path : null;
  const folds = useSearchFolds(query, useFolds(`owo-changes-folders:${project.id}:${id}`));
  const folders = useFolders(files, selected, folds);
  const menu = useFileMenu(isStaged ? { project, onUnstage: unstage, fixed } : { project, onStage: stage, onDiscard: discard, fixed });
  // Files in conflict are changes that cannot be staged yet. They have a view of their own.
  const conflicts = isStaged ? [] : status.conflicts.map((entry) => entry.path);
  const movable = useMemo(() => isStaged ? files : files.filter(canStage), [files, isStaged]);
  const movableAt = useMemo(() => countInside(movable.map((file) => file.path)), [movable]);
  return {
    id,
    files,
    movable,
    movableAt,
    note: (file: FileChange) => {
      const both = changes.partial.get(file.path);
      return both && [t('changes.partial'), partsOf(t, both[id])].join(' · ');
    },
    selected,
    folders,
    menu: menu.entries,
    folderMenu: (path: string) => menu.folder(path, filesIn(path, files), !!query),
    conflicts: conflicts.length,
    /** By the folder that shows them. */
    conflictsAt: countAt(folders.rows, conflicts),
    /** Takes files, or all of a folder, to the other list. */
    move: isStaged ? unstage : stage,
    discard: isStaged ? undefined : (file: FileChange) => discard([file]),
    /** Why nothing can go to the other list now. */
    fixed,
    busy: changes.busy === (isStaged ? 'unstage' : 'stage'),
  };
}

/** What is not staged and what is: each can be folded, and one switch decides how both show their files. */
export function useChangeLists(project: Project, status: Status, changes: Changes, query: string) {
  const [view, show] = useFilesView('changes');
  const { folds, change } = useSearchFolds(query, useFolds(`owo-changes-parts:${project.id}`));
  const unstaged = usePart(project, status, changes, 'unstaged', query);
  const staged = usePart(project, status, changes, 'staged', query);
  const parts = [unstaged, staged].map((part) => {
    const open = folds[part.id] !== false;
    return { ...part, open, toggle: () => change({ [part.id]: !open }) };
  });
  const open = parts.some((part) => part.folders.open);
  return {
    view,
    show,
    parts,
    /** A file can be in both. */
    count: useMemo(
      () => new Set([...unstaged.files, ...staged.files].map((file) => file.path)).size,
      [unstaged.files, staged.files],
    ),
    folders: {
      any: parts.some((part) => part.folders.inside.size > 0),
      open,
      foldAll: () => parts.forEach((part) => part.folders.setAll(!open)),
    },
  };
}

export type ChangePart = ReturnType<typeof useChangeLists>['parts'][number];

export function changedLines(path: string, hunk: Hunk): FileDiff {
  const lines = hunk.lines.filter(({ kind }) => kind === 'added' || kind === 'removed');
  return {
    path, version: hunk.fingerprint, binary: false, truncated: false,
    hunks: [{ ...hunk, header: '', lines }],
  };
}

export interface Both {
  staged?: number;
  unstaged?: number;
}

export function partialPaths({ staged, unstaged }: Pick<Status, 'staged' | 'unstaged'>) {
  const included = new Set(staged.map(({ path }) => path));
  return unstaged.filter(({ path }) => included.has(path));
}

export const countParts = (diff?: FileDiff) =>
  diff && !diff.binary && !diff.truncated && diff.hunks.length ? diff.hunks.length : undefined;

const partsOf = (t: Translate, count?: number) =>
  count === undefined ? t('changes.parts_unknown') : t('changes.parts', { count });

const readDiff = (base: string, file: FileChange, staged: boolean) =>
  api.get<FileDiff>(`${base}/diff`, { path: file.path, staged, untracked: !staged && file.kind === 'untracked' });

async function readBoth(base: string, file: FileChange): Promise<Both> {
  if (file.submodule) return {};
  const count = (staged: boolean) => readDiff(base, file, staged).then(countParts, () => undefined);
  const [staged, unstaged] = await Promise.all([count(true), count(false)]);
  return { staged, unstaged };
}

/** Only split files need the extra reads. Never start a Git process per file at once. */
export function usePartial(base: string, project: string, status: Status) {
  const files = useMemo(() => partialPaths(status), [status]);
  const key = files.length ? JSON.stringify([base, files]) : null;
  const counts = useResource(key, async () => {
    const found: [string, Both][] = [];
    for (const file of files) found.push([file.path, await readBoth(base, file)]);
    return found;
  }, 4000, sameContent);
  useChanged(project, counts.reload);
  return useMemo(() => new Map<string, Both>(counts.data ?? files.map(({ path }) => [path, {}])), [counts.data, files]);
}

export function commitItem(t: Translate, path: string, both?: Both) {
  if (!both) return path;
  return [path, t('changes.partial'), t('changes.in_commit', {
    staged: partsOf(t, both.staged), left: partsOf(t, both.unstaged),
  })].join(' · ');
}

export async function commitItems(t: Translate, base: string, status: Status) {
  const partial = new Map<string, Both>();
  for (const file of partialPaths(status)) partial.set(file.path, await readBoth(base, file));
  return status.staged.map(({ path }) => commitItem(t, path, partial.get(path)));
}

export function discardItem(t: Translate, path: string, both?: Both) {
  if (!both) return path;
  if (!both.staged || !both.unstaged) return `${path} · ${t('changes.keep_staged')}`;
  return `${path} · ${t('changes.discard_parts', {
    left: partsOf(t, both.unstaged), staged: partsOf(t, both.staged),
  })}`;
}

export async function discardDetails(t: Translate, base: string, files: FileChange[], status: Status) {
  const partial = new Set(partialPaths(status).map(({ path }) => path));
  const items = [];
  let preview: FileDiff | undefined;
  for (const file of files) {
    const both = partial.has(file.path);
    if (!both && (files.length > 1 || file.kind === 'untracked')) {
      items.push(file.path);
      continue;
    }
    const diff = await readDiff(base, file, false);
    const staged = both ? countParts(await readDiff(base, file, true)) : undefined;
    const unstaged = countParts(diff);
    items.push(discardItem(t, file.path, both ? { staged, unstaged } : undefined));
    if (files.length === 1 && unstaged === 1) {
      preview = changedLines(file.path, diff.hunks[0]!);
    }
  }
  const lines = [];
  if (files.some((file) => file.kind !== 'untracked')) lines.push(t('changes.saved_backup'));
  if (files.some((file) => file.kind === 'untracked')) lines.push(t('changes.saved_new'));
  return { lines, items, diff: preview };
}
