import type { Folds } from './folds';
import type { Shared } from './shared';
import { buildTree, byName, type Folder } from './tree';

/** With more boxes than this in their column, nobody sees all of them at once. */
const MOST_BOXES = 8;
/** So many of an open folder are drawn. The others are in its window. */
const MOST_INSIDE = 20;

/** A folder with two files or more that connect conversations. */
export interface FolderBox {
  kind: 'folder';
  /** Its path. The whole project has none. */
  id: string;
  /** What it is called below the box around it. */
  name: string;
  /** Its own path, and those of the folders that share its row because nothing else is in them. */
  row: string[];
  open: boolean;
  /** All files in it, however deep. */
  files: Shared[];
  talks: string[];
  clashing: string[];
  /** The files that conversations clash on. */
  clashes: Shared[];
  inside: FileBox[];
  /** How many of those inside are not drawn. */
  unshown: number;
}

export type FileBox = FolderBox | Shared;

interface Group {
  path: string;
  row: string[];
  /** Files that lie right in it, or alone in a folder of their own. */
  loose: string[];
  groups: Group[];
  /** How many lie right in it. */
  direct: number;
}

// A folder for one file says nothing that the file does not say.
const isAlone = ({ loose, groups }: Group) => loose.length === 1 && !groups.length;

function groupOf(folder: Folder, row: string[]): Group {
  const below = [...folder.folders.values()].map((next) => {
    const passed = [next.path];
    while (!next.files.length && next.folders.size === 1) {
      next = [...next.folders.values()][0]!;
      passed.push(next.path);
    }
    return groupOf(next, passed);
  });
  return {
    path: folder.path,
    row,
    loose: [...folder.files, ...below.filter(isAlone).flatMap(({ loose }) => loose)],
    groups: below.filter((group) => !isAlone(group)),
    direct: folder.files.length,
  };
}

const filesOf = ({ loose, groups }: Group): string[] => [...loose, ...groups.flatMap(filesOf)];
const depthOf = ({ path }: Group) => path.split('/').length;

/**
 * Which folders get a box: those that hold two files or more themselves. As
 * long as these are too many, the deepest ones give way to the folder around
 * them. What somebody has opened or closed keeps its box.
 */
function boxesOf(root: Group, folds: Folds): Set<Group> {
  const isTouched = ({ row }: Group) => row.some((path) => folds[path] !== undefined);
  const isOpen = ({ row }: Group) => row.some((path) => folds[path]);
  const holdsOpen = ({ groups }: Group): boolean => groups.some((group) => isOpen(group) || holdsOpen(group));
  const boxes = new Set<Group>();
  const passed: Group[] = [];
  const look = (group: Group) => {
    if (group.direct > 1 || !group.groups.length || isTouched(group)) return void boxes.add(group);
    passed.push(group);
    group.groups.forEach(look);
  };
  root.groups.forEach(look);
  const count = ({ loose, groups }: Group): number => loose.length + groups.reduce((sum, group) => sum + (boxes.has(group) ? 1 : count(group)), 0);
  const deepest = passed.filter((group) => !holdsOpen(group)).sort((one, other) => depthOf(other) - depthOf(one) || count(other) - count(one));
  for (const group of deepest) {
    if (count(root) <= MOST_BOXES) break;
    boxes.add(group);
  }
  return boxes;
}

/** The files that connect conversations, in the box of the whole project. `files` stand in the order of their conversations. */
export function foldShared(files: Shared[], folds: Folds): FolderBox {
  const known = new Map(files.map((file, at) => [file.id, { file, at }]));
  const root = groupOf(buildTree(files.map(({ id }) => id)), []);
  const boxes = boxesOf(root, folds);
  /** Folders without a box of their own leave what is in them to the box around. */
  const partsOf = ({ loose, groups }: Group): (Group | string)[] => [...loose, ...groups.flatMap((group) => (boxes.has(group) ? [group] : partsOf(group)))];
  const drawn = (group: Group, above: string, parts: (Group | string)[]): FolderBox => {
    const mine = filesOf(group).map((path) => known.get(path)!.file);
    const open = group === root || group.row.some((path) => folds[path]);
    const all = open ? parts.map((part) => (typeof part === 'string' ? known.get(part)!.file : drawn(part, group.path, [...part.groups, ...part.loose]))) : [];
    const kept = new Set([...all].sort((one, other) => weight(other) - weight(one)).slice(0, MOST_INSIDE));
    return {
      kind: 'folder',
      id: group.path,
      name: above ? group.path.slice(above.length + 1) : group.path,
      row: group.row,
      open,
      files: mine,
      talks: [...new Set(mine.flatMap(({ talks }) => talks))],
      clashing: [...new Set(mine.flatMap(({ clashing }) => clashing))],
      clashes: mine.filter(({ clashing }) => clashing.length > 0),
      inside: all.filter((box) => kept.has(box)).sort((one, other) => place(one) - place(other) || byName(one.id, other.id)),
      unshown: all.length - kept.size,
    };
  };
  /** Where its files stand on average, so that few lines cross. */
  const place = (box: FileBox) => {
    const mine = box.kind === 'folder' ? box.files : [box];
    return mine.reduce((sum, { id }) => sum + known.get(id)!.at, 0) / mine.length;
  };
  return drawn(root, '', partsOf(root));
}

/** What somebody opened stays, then what conversations clash on, then what connects the most. */
const weight = (box: FileBox) => (box.kind === 'folder' && box.open ? 10_000 : 0) + (box.clashing.length ? 1000 : 0) + box.talks.length;

/** Every box that a line can end at: open folders leave that to what is in them. */
export const endsOf = (box: FolderBox): FileBox[] =>
  box.inside.flatMap((one) => (one.kind === 'folder' && one.open ? endsOf(one) : [one]));
