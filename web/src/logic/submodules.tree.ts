import type { Submodule } from '../api/submodules';
import { findFiles, type TreeRow } from '../lib/tree';

/** Give each submodule one independent row with its whole path, never its contents. */
export function moduleRows(rows: TreeRow[], list: Submodule[], query: string) {
  const modules = new Map(list.map((one) => [one.path, one]));
  if (!modules.size) return { rows, modules };
  // The lists can briefly overlap when a file replaces a submodule.
  for (const row of rows) if (!row.folder) modules.delete(row.path);
  const paths = [...modules.keys()];
  const matching = query.trim() ? findFiles(paths, query, paths.length) : paths;
  const parts = matching.map((path) => ({ path, name: path, depth: 0, folder: false, open: false, ignored: false }));
  return { rows: [...parts, ...rows], modules };
}
