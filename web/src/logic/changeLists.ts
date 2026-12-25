import type { FileChange, Project, Status } from '../api/types';
import { useFolds } from '../lib/folds';
import { countAt, filesIn } from '../lib/tree';
import { useFilesView, useFolders } from './changedTree';
import type { useChanges } from './changes';
import { useFileMenu } from './menus';

type Changes = ReturnType<typeof useChanges>;
type PartId = 'unstaged' | 'staged';

/** One of the two lists: what it holds, how much of it is shown, and what can be done with it. */
function usePart(project: Project, status: Status, changes: Changes, id: PartId) {
  const files = status[id];
  const { selection, stage, unstage, discard } = changes;
  const isStaged = id === 'staged';
  const selected = selection && selection.staged === isStaged ? selection.path : null;
  const folders = useFolders(files, selected, useFolds(`owo-changes-folders:${project.id}:${id}`));
  const menu = useFileMenu(isStaged ? { project, onUnstage: unstage } : { project, onStage: stage, onDiscard: discard });
  // Files in conflict are changes that cannot be staged yet. They have a view of their own.
  const conflicts = isStaged ? [] : status.conflicts.map((entry) => entry.path);
  return {
    id,
    files,
    selected,
    folders,
    menu: menu.entries,
    folderMenu: (path: string) => menu.folder(path, filesIn(path, files)),
    conflicts: conflicts.length,
    /** By the folder that shows them. */
    conflictsAt: countAt(folders.rows, conflicts),
    /** Takes files, or all of a folder, to the other list. */
    move: isStaged ? unstage : stage,
    discard: isStaged ? undefined : (file: FileChange) => discard([file]),
    busy: changes.busy === (isStaged ? 'unstage' : 'stage'),
  };
}

/** What is not staged and what is: each can be folded, and one switch decides how both show their files. */
export function useChangeLists(project: Project, status: Status, changes: Changes) {
  const [view, show] = useFilesView('changes');
  const { folds, change } = useFolds(`owo-changes-parts:${project.id}`);
  const unstaged = usePart(project, status, changes, 'unstaged');
  const staged = usePart(project, status, changes, 'staged');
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
    count: new Set([...status.unstaged, ...status.staged].map((file) => file.path)).size,
    folders: {
      any: parts.some((part) => part.folders.inside.size > 0),
      open,
      foldAll: () => parts.forEach((part) => part.folders.setAll(!open)),
    },
  };
}

export type ChangePart = ReturnType<typeof useChangeLists>['parts'][number];
