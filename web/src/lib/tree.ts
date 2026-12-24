/** Files of a project as a tree, the way editors show them. */

interface Folder {
  path: string;
  name: string;
  folders: Map<string, Folder>;
  files: string[];
}

export interface TreeRow {
  path: string;
  name: string;
  depth: number;
  folder: boolean;
  open: boolean;
}

const nameOf = (path: string) => path.slice(path.lastIndexOf('/') + 1);
const byName = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' }).compare;

export function buildTree(files: string[]): Folder {
  const root: Folder = { path: '', name: '', folders: new Map(), files: [] };
  for (const file of files) {
    let at = root;
    for (const name of file.split('/').slice(0, -1)) {
      let next = at.folders.get(name);
      if (!next) {
        next = { path: at.path ? `${at.path}/${name}` : name, name, folders: new Map(), files: [] };
        at.folders.set(name, next);
      }
      at = next;
    }
    at.files.push(file);
  }
  return root;
}

/** The rows that can be seen: folders first, and only what is unfolded. */
export function visibleRows(folder: Folder, open: ReadonlySet<string>, depth = 0): TreeRow[] {
  const rows: TreeRow[] = [];
  for (let inside of [...folder.folders.values()].sort((one, two) => byName(one.name, two.name))) {
    // Folders that contain nothing but one folder share a row: `src/main/java`.
    let name = inside.name;
    while (inside.files.length === 0 && inside.folders.size === 1) {
      inside = [...inside.folders.values()][0]!;
      name += `/${inside.name}`;
    }
    const isOpen = open.has(inside.path);
    rows.push({ path: inside.path, name, depth, folder: true, open: isOpen });
    if (isOpen) rows.push(...visibleRows(inside, open, depth + 1));
  }
  for (const path of [...folder.files].sort((one, two) => byName(nameOf(one), nameOf(two)))) {
    rows.push({ path, name: nameOf(path), depth, folder: false, open: false });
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

/** `src/a/b.ts` lies in `src` and `src/a`. */
export const foldersOf = (path: string) =>
  path.split('/').slice(0, -1).map((_, at, parts) => parts.slice(0, at + 1).join('/'));
