/** What was found before a commit or a push. The secret itself never comes here. */
export type SecretKind = 'key' | 'private_key' | 'address' | 'password' | 'random' | 'login' | 'file';

export interface Finding {
  id: string;
  /** Null before it is committed. */
  commit: string | null;
  path: string;
  /** Null if the whole file is meant. */
  line: number | null;
  level: 'ask' | 'stop';
  kind: SecretKind;
  service: string | null;
  /** The first letters of a long key, or dots. */
  hint: string;
}

export interface Screening {
  findings: Finding[];
  more: number;
  /** Files with settings that are not text. */
  unread: string[];
  /** Nothing could be checked. */
  failed: boolean;
}

/** What is about to happen. */
export type Before =
  | { before: 'commit' | 'amend' | 'push' | 'push_wiki' }
  | { before: 'push_tags'; names: string[]; remote?: string }
  | { before: 'commit_wiki'; place: 'project' | 'github' }
  | { before: 'commit_file'; path: string }
  | { before: 'task'; task: string };

/** Stands among the accepted ids if nothing could be checked. */
export const UNCHECKED = 'unchecked';

export interface Hook {
  /** `taken`: somebody else has a hook there. `elsewhere`: hooks are kept in another folder. */
  state: 'off' | 'on' | 'taken' | 'elsewhere';
  path: string;
}
