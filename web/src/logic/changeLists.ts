import { useMemo } from 'react';
import type { FileChange, Project, Status } from '../api/types';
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
