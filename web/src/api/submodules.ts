import type { Commit } from './types';

/** What goes away together with the folder of a submodule. */
export interface Loss {
  path: string;
  /** Never pushed, as far as this computer knows. */
  commits: number;
  /** With changes, and new ones. */
  files: number;
  /** Made by this program, with something that no server has. */
  backups: number;
  /** The first names. */
  ignored: string[];
  more_ignored: boolean;
  /** What was seen. Sent back when somebody agrees to lose it. */
  state: string;
}

/** Where a submodule is, compared with the commit that the project notes. */
export type Standing =
  | { is: 'missing' | 'same' | 'unknown' | 'conflict' }
  | { is: 'older' | 'newer'; by: number }
  /** Both have commits that the other one lacks. */
  | { is: 'apart'; missing: number; extra: number };

export interface Address {
  url: string;
  host: string;
  encrypted: boolean;
}

/** Why a submodule is not downloaded. */
export type Problem =
  | 'no_address'
  | 'no_remote'
  | 'program'
  | 'local'
  | 'kind'
  | 'incomplete'
  | 'odd'
  | 'taken'
  | 'password';

/** Another repository inside the project. */
export interface Submodule {
  path: string;
  standing: Standing;
  /** The commit the project notes. `null` in a conflict. */
  noted: string | null;
  open: string | null;
  branch: string | null;
  /** What is contacted in the end, after the settings of the user are applied. */
  address: Address | null;
  /** What the project says instead, if that is something else. */
  written: string | null;
  /** As it stands in the project, where it can build on the address of the project. */
  declared: string | null;
  /** The project names a new address, and the user has not agreed to it. */
  offered: Address | null;
  /** Not on a server that the project itself comes from. */
  elsewhere: boolean;
  /** Going to the noted commit needs an answer of the server. */
  contact: boolean;
  problem: Problem | null;
  /** Files with changes that Git knows, and the names of the first ones. */
  changed: number;
  changes: string[];
  untracked: number;
  operation: string | null;
  /** Submodules of its own. */
  inner: number;
}

/** What became of one after the user agreed. */
export interface Updated {
  path: string;
  /** Name of the error. `null` if it is at the noted commit now. */
  error: string | null;
  detail: string;
  /** Commits that were on no branch are in a backup of the submodule. */
  kept: boolean;
  inner: number;
}

/** A submodule that a commit would move away from commits that are noted now. */
export interface Turn {
  id: string;
  path: string;
  from: string;
  to: string;
  standing: Standing;
}

/** What is different in a submodule, as part of the changed files. */
export interface Inside {
  /** Another commit is open than the one that is noted. */
  commit: boolean;
  /** Its files have changes. Only the submodule itself can commit them. */
  changes: boolean;
  untracked: boolean;
}

/** The project notes another commit than before. Null: there was none, or there is none any more. */
export interface Step {
  path: string;
  from: string | null;
  to: string | null;
}

/** What lies between two commits of a submodule. */
export interface Walk {
  /** Seen from the first one. */
  standing: Standing;
  /** The newest commits that came along. */
  more: Commit[];
  /** The newest ones that are not part of it any more. */
  gone: Commit[];
}

/** Commits that the project needs and nobody else can get yet. */
export interface Unpushed {
  path: string;
  commits: number;
}

/** What goes away together with the folder of a submodule. */
export interface Loss {
  path: string;
  /** Never pushed, as far as this computer knows. */
  commits: number;
  /** With changes, and new ones. */
  files: number;
  /** Made by this program, with something that no server has. */
  backups: number;
  /** The first names. */
  ignored: string[];
  more_ignored: boolean;
  /** What was seen. Sent back when somebody agrees to lose it. */
  state: string;
}

/** Where an address leads that somebody types. Nobody was contacted. */
export type Offer = Pick<Submodule, 'address' | 'written' | 'elsewhere' | 'problem'>;

/** What the server of a submodule has, compared with the commit that is open. */
export interface Newest extends Walk {
  branch: string;
  commit: string;
  open: string;
}

/** What goes away together with a submodule. Its history stays on this computer. */
export interface Parting {
  /** The state it was made from. */
  seen: string;
  /** With changes. They go into a backup of the submodule. */
  changes: string[];
  /** Not in a backup. */
  ignored: string[];
  more_ignored: boolean;
  /** Commits that no server has, as far as this computer knows. */
  unpushed: number;
}

/** The commits a submodule has on both sides of a conflict. */
export interface SubmoduleSides {
  /** `null` if a side does not have it any more. */
  ours: string | null;
  theirs: string | null;
  /** `null` if it is not downloaded. */
  open: string | null;
}

/** A project of the list that is a submodule of another one there. */
export interface Part {
  project: string;
  /** The innermost project around it. */
  parent: string;
}
