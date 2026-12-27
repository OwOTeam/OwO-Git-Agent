import { useMemo, useState, useSyncExternalStore } from 'react';
import type { Folds, FoldState } from '../lib/folds';
import { buildTree, countInside, findFiles, foldersOf, openFolders, rowFor, rowId, visibleRows } from '../lib/tree';

export type FilesView = 'list' | 'folders';

/** Looking at what was done and getting a commit ready are two things, so each has its own view. */
const KEYS = { commit: 'owo-files-view', changes: 'owo-changes-view' };
const SEARCH_AFTER = 8;
const NO_FOLDS: Folds = {};
const listeners = new Set<() => void>();
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

/** How changed files are shown: remembered, and the same for all projects. */
export function useFilesView(of: keyof typeof KEYS): [FilesView, (view: FilesView) => void] {
  const key = KEYS[of];
  const set = (view: FilesView) => {
    localStorage.setItem(key, view);
    listeners.forEach((listener) => listener());
  };
  return [useSyncExternalStore(subscribe, () => (localStorage.getItem(key) === 'folders' ? 'folders' : 'list')), set];
}

/** Changed files in their folders. All folders are open until somebody folds them. */
export function useFolders(files: { path: string }[], selected: string | null, { folds, change }: FoldState) {
  const paths = useMemo(() => files.map((file) => file.path), [files]);
  const tree = useMemo(() => buildTree(paths), [paths]);
  const inside = useMemo(() => countInside(paths), [paths]);
  const rows = useMemo(() => visibleRows(tree, openFolders(inside.keys(), folds)), [tree, inside, folds]);
  const set = (folders: Iterable<string>, open: boolean) => change(Object.fromEntries([...folders].map((path) => [path, open])));
  const chosen = selected === null ? undefined : rowFor(rows, selected);
  return {
    rows,
    /** How many files changed in a folder. */
    inside,
    /** The row of the selected file, or of the folded folder that it is in. */
    chosen: chosen && rowId(chosen),
    toggle: (path: string) => {
      const isOpen = rows.some((row) => row.folder && row.open && row.path === path);
      // It can share its row with folders around it that were folded before.
      set(isOpen ? [path] : [path, ...foldersOf(path)], !isOpen);
    },
    /** Whether any folder is open, so that folding all of them does something. */
    open: rows.some((row) => row.open),
    setAll: (open: boolean) => set(inside.keys(), open),
    /** Opens what a file lies in. */
    reach: (path: string) => set(foldersOf(path), true),
  };
}

export type FoldersState = ReturnType<typeof useFolders>;

export const canSearchPaths = (count: number) => count > SEARCH_AFTER;

/** Search all paths before limiting the number of rows drawn on screen. */
export function matchingPaths<File extends { path: string }>(files: File[], query: string): File[] {
  if (!query.trim()) return files;
  const byPath = new Map(files.map((file) => [file.path, file]));
  return findFiles([...byPath.keys()], query, Infinity).map((path) => byPath.get(path)!);
}

export function usePathMatches<File extends { path: string }>(files: File[], query: string) {
  return useMemo(() => matchingPaths(files, query), [files, query]);
}

/** New search results start open. Folding them leaves the regular view as it was. */
export function useSearchFolds(query: string, regular: FoldState): FoldState {
  const [search, setSearch] = useState<{ query: string; folds: Folds }>();
  const folds = search?.query === query ? search.folds : NO_FOLDS;
  if (search && search.query !== query) setSearch(undefined);
  return query ? { folds, change: (more) => setSearch({ query, folds: { ...folds, ...more } }) } : regular;
}

/** Path lists use the same view as commits. Their folds last as long as the panel. */
export function useChangedTree(files: { path: string }[], selected: string | null, query: string) {
  const [view, setView] = useFilesView('commit');
  const [folds, setFolds] = useState<Folds>({});
  const folders = useFolders(files, selected, useSearchFolds(query, { folds, change: (more) => setFolds({ ...folds, ...more }) }));
  return {
    view,
    show: (next: FilesView) => {
      // What was chosen in the list can be seen in its folder as well.
      if (selected) folders.reach(selected);
      setView(next);
    },
    folders,
  };
}
