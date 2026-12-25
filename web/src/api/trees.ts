import type { Loss } from './submodules';
import type { Commit, Project } from './types';

/** A further folder of a project, with a branch of its own. */
export interface Tree {
  /** The project it belongs to. */
  parent: string;
  /** Works like a project, but is none. */
  project: Project;
  branch: string | null;
  /** A task of an agent made it. */
  task: boolean;
}

/** One of the folders of a repository, and what is going on there. */
export interface TreeView {
  id: string;
  path: string;
  name: string;
  /** The folder in which the repository was made. */
  main: boolean;
  /** Only the history is there, and no files. */
  bare: boolean;
  /** It is in the list of projects by itself. */
  listed: boolean;
  branch: string | null;
  head: string | null;
  /** Protected from deletion. The reason can be empty. */
  locked: string | null;
  /** The folder is gone. */
  missing: boolean;
  /** There is one in its place, but it has lost the link to the repository. */
  loose: boolean;
  /** Made for a task. Without a title if its notes cannot be read. */
  task: { title: string | null } | null;
  changed: number | null;
  operation: string | null;
}

export interface TreeSize {
  size: number;
  ignored: number;
}

/** What goes away together with a folder. */
export interface Farewell {
  seen: string;
  changes: string[];
  ignored: string[];
  more_ignored: boolean;
  /** On no branch. */
  commits: Commit[];
  more_commits: boolean;
  /** Submodules whose history is kept there, with what is nowhere else. */
  submodules: Loss[];
  /** Other repositories in the folder. No backup has them. */
  repositories: string[];
  operation: string | null;
}

/** What goes away for good with the entries of folders that are gone. */
export interface Oblivion {
  seen: string;
  /** Those that are really gone. The others stay. */
  trees: string[];
  submodules: Loss[];
}

/** What is checked out in a new folder. */
export type TreeStart =
  | { of: 'branch'; name: string; remote: boolean }
  | { of: 'new'; name: string; start: string | null }
  | { of: 'commit'; commit: string };
