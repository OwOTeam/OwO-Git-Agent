import { useMemo, useState, useSyncExternalStore } from 'react';
import type { FileChange } from '../api/types';
import { buildTree, countInside, foldersOf, visibleRows } from '../lib/tree';

export type FilesView = 'list' | 'folders';

const KEY = 'owo-files-view';
const listeners = new Set<() => void>();
const read = (): FilesView => (localStorage.getItem(KEY) === 'folders' ? 'folders' : 'list');
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

/** How the files of a commit are shown: remembered, and the same for all projects. */
function useFilesView(): [FilesView, (view: FilesView) => void] {
  const set = (view: FilesView) => {
    localStorage.setItem(KEY, view);
    listeners.forEach((listener) => listener());
  };
  return [useSyncExternalStore(subscribe, read), set];
}

/** Changed files as a list or in their folders. All folders are open at first. */
export function useChangedTree(files: FileChange[], selected: string | null) {
  const [view, setView] = useFilesView();
  const [closed, setClosed] = useState<ReadonlySet<string>>(new Set());
  const paths = useMemo(() => files.map((file) => file.path), [files]);
  const tree = useMemo(() => buildTree(paths), [paths]);
  const inside = useMemo(() => countInside(paths), [paths]);
  const rows = useMemo(
    () => visibleRows(tree, new Set([...inside.keys()].filter((path) => !closed.has(path)))),
    [tree, inside, closed],
  );
  const open = rows.some((row) => row.open);
  return {
    view,
    show: (next: FilesView) => {
      // What was chosen in the list can be seen in its folder as well.
      if (selected) setClosed(new Set([...closed].filter((path) => !foldersOf(selected).includes(path))));
      setView(next);
    },
    rows,
    /** How many files changed in a folder. */
    inside,
    toggle: (path: string) => {
      const next = new Set(closed);
      if (!next.delete(path)) next.add(path);
      setClosed(next);
    },
    /** Whether any folder is open, so that folding all of them does something. */
    open,
    foldAll: () => setClosed(new Set(open ? inside.keys() : [])),
  };
}
