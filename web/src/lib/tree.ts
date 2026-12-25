/** Files of a project as a tree, the way editors show them. */

export interface Folder {
  path: string;
  name: string;
  folders: Map<string, Folder>;
  files: string[];
  ignored: boolean;
}

export interface TreeRow {
  path: string;
  name: string;
  depth: number;
  folder: boolean;
  open: boolean;
  ignored: boolean;
}

/** A file can have made way for a folder of the same name, so the path alone does not say which row it is. */
export const rowId = ({ path, folder }: TreeRow) => (folder ? `${path}/` : path);

const nameOf = (path: string) => path.slice(path.lastIndexOf('/') + 1);
export const byName = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' }).compare;

/** `ignored` are further files, and folders that end with a slash. */
export function buildTree(files: string[], ignored: string[] = []): Folder {
  const root: Folder = { path: '', name: '', folders: new Map(), files: [], ignored: false };
  const folders = new Set(ignored);
  for (const file of [...files, ...ignored]) {
    let at = root;
    for (const name of file.split('/').slice(0, -1)) {
      let next = at.folders.get(name);
      if (!next) {
        const path = at.path ? `${at.path}/${name}` : name;
        next = { path, name, folders: new Map(), files: [], ignored: at.ignored || folders.has(`${path}/`) };
        at.folders.set(name, next);
      }
      at = next;
    }
    if (!file.endsWith('/')) at.files.push(file);
  }
  return root;
}

/**
 * The rows that can be seen: folders first, and only what is unfolded.
 * `ignored` are the files that Git leaves out.
 */
export function visibleRows(folder: Folder, open: ReadonlySet<string>, ignored: ReadonlySet<string> = new Set(), depth = 0): TreeRow[] {
  const rows: TreeRow[] = [];
  for (let inside of [...folder.folders.values()].sort((one, two) => byName(one.name, two.name))) {
    // Folders that contain nothing but one folder share a row: `src/main/java`.
    let name = inside.name;
    // Ignored folders keep their own: what is in them is only read once they are open.
    while (inside.files.length === 0 && inside.folders.size === 1) {
      const only = [...inside.folders.values()][0]!;
      if (only.ignored) break;
      inside = only;
      name += `/${inside.name}`;
    }
    const isOpen = open.has(inside.path);
    rows.push({ path: inside.path, name, depth, folder: true, open: isOpen, ignored: inside.ignored });
    if (isOpen) rows.push(...visibleRows(inside, open, ignored, depth + 1));
  }
  for (const path of [...folder.files].sort((one, two) => byName(nameOf(one), nameOf(two)))) {
    rows.push({ path, name: nameOf(path), depth, folder: false, open: false, ignored: ignored.has(path) });
  }
  return rows;
}

/** Files whose path contains every word, those with a hit in the name first. */
export function findFiles(files: string[], query: string, most: number): string[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const hits = files.filter((file) => words.every((word) => file.toLowerCase().includes(word)));
  const inName = (file: string) => words.every((word) => nameOf(file).toLowerCase().includes(word));
  return [...hits.filter(inName), ...hits.filter((file) => !inName(file))].slice(0, most);
}

/** How many of the files lie in each folder, however deep. */
export function countInside(files: string[]): Map<string, number> {
  const counts = new Map<string, number>();
  for (const folder of files.flatMap(foldersOf)) counts.set(folder, (counts.get(folder) ?? 0) + 1);
  return counts;
}

/** `src/a/b.ts` lies in `src` and `src/a`. */
export const foldersOf = (path: string) =>
  path.split('/').slice(0, -1).map((_, at, parts) => parts.slice(0, at + 1).join('/'));

/**
 * The folders that are open, when all of them are until somebody folds them.
 * What lies in a folded folder counts as folded, too: once it is the only one
 * left in there, both share a row, and that must not open by itself.
 */
export const openFolders = (folders: Iterable<string>, folds: Record<string, boolean>): Set<string> =>
  new Set([...folders].filter((path) => ![path, ...foldersOf(path)].some((one) => folds[one] === false)));

/** The row that stands for a file: its own, or the folded folder that hides it. */
export function rowFor(rows: TreeRow[], file: string): TreeRow | undefined {
  const own = rows.find((row) => !row.folder && row.path === file);
  if (own) return own;
  const around = new Set(foldersOf(file));
  return rows.find((row) => row.folder && !row.open && around.has(row.path));
}

/** How many of the files belong to each row: to the folder that is closest to them, among those that can be seen. */
export function countAt(rows: TreeRow[], files: string[]): Map<string, number> {
  const seen = new Set(rows.filter((row) => row.folder).map((row) => row.path));
  const counts = new Map<string, number>();
  for (const file of files) {
    const at = foldersOf(file).findLast((folder) => seen.has(folder));
    if (at !== undefined) counts.set(at, (counts.get(at) ?? 0) + 1);
  }
  return counts;
}

/** The files that lie in a folder, however deep. */
export const filesIn = <File extends { path: string }>(folder: string, files: File[]) =>
  files.filter((file) => file.path.startsWith(`${folder}/`));
