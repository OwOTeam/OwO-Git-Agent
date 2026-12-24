// Mirrors `docs/api/openapi.json`. The browser tests check real answers
// against that file.

import type { Label, Updates } from './moreTypes';

export type * from './taskTypes';
import type { Rehearsing } from './taskTypes';

export interface ErrorBody {
  code: string;
  message: string;
  trace_id: string;
  details: { text: string }[];
}

export type InterfaceId = 'glass' | 'classic';
export type Motion = 'system' | 'on' | 'off';

export type Theme = 'system' | 'light' | 'dark';
export type Language = 'en' | 'zh-CN' | 'de';
export type AiPolicy = 'ask' | 'local_only' | 'allow';

export interface Project {
  id: string;
  path: string;
  name: string;
  group: string;
  pinned: boolean;
  ai_policy: AiPolicy;
  logo: LogoChoice;
  /** Folder with the wiki. Null: it is looked for. */
  wiki: string | null;
  /** Answers questions about this project. Null: the usual model. */
  /** Whether agents get the skill of the program here. Null: not decided. */
  skill_pack: boolean | null;
  chat_model: ModelChoice | null;
  /** Runs after a task of an agent. */
  check: TaskCheck | null;
}

export interface ModelChoice {
  provider: string;
  model: string;
}

export type OperationKind = 'merge' | 'rebase' | 'cherry_pick' | 'revert';

export interface Summary {
  id: string;
  error: string | null;
  branch: string | null;
  upstream: string | null;
  ahead: number;
  behind: number;
  /** Distinct files. The next three can add up to more. */
  changed: number;
  staged: number;
  modified: number;
  untracked: number;
  conflicts: number;
  /** The branch exists only here, although there is a remote. */
  unpublished: boolean;
  operation: OperationKind | null;
  fetched_at: string | null;
  fetch_error: string | null;
}

export type ChangeKind =
  | 'added'
  | 'modified'
  | 'deleted'
  | 'renamed'
  | 'copied'
  | 'type_changed'
  | 'untracked';

export interface FileChange {
  path: string;
  old_path: string | null;
  kind: ChangeKind;
}

export type ConflictKind =
  | 'both_modified'
  | 'both_added'
  | 'both_deleted'
  | 'added_by_us'
  | 'added_by_them'
  | 'deleted_by_us'
  | 'deleted_by_them';

export interface ConflictEntry {
  path: string;
  kind: ConflictKind;
}

export interface Operation {
  kind: OperationKind;
  step: number | null;
  total: number | null;
  branch: string | null;
}

export interface Status {
  head: string | null;
  branch: string | null;
  upstream: string | null;
  upstream_gone: boolean;
  ahead: number;
  behind: number;
  stashes: number;
  staged: FileChange[];
  unstaged: FileChange[];
  conflicts: ConflictEntry[];
  operation: Operation | null;
}

export interface DiffLine {
  kind: 'context' | 'added' | 'removed' | 'no_newline';
  old_no: number | null;
  new_no: number | null;
  text: string;
}

export interface Hunk {
  header: string;
  lines: DiffLine[];
  fingerprint: string;
}

export interface FileDiff {
  path: string;
  binary: boolean;
  truncated: boolean;
  hunks: Hunk[];
  /** Changes whenever one of the two sides does. */
  version: string;
}

export interface Commit {
  id: string;
  parents: string[];
  author: string;
  email: string;
  date: string;
  refs: string[];
  subject: string;
}

export interface CommitDetail extends Commit {
  message: string;
  committer: string;
  committer_email: string;
  committed_at: string;
  /** All branches and tags that point here. */
  labels: Label[];
  files: FileChange[];
}

export interface Branch {
  name: string;
  remote: boolean;
  current: boolean;
  head: string;
  upstream: string | null;
  upstream_gone: boolean;
  ahead: number;
  behind: number;
  date: string;
  subject: string;
}

export interface Stash {
  index: number;
  date: string;
  message: string;
}

export interface CommitPage {
  commits: Commit[];
  next_cursor: string | null;
}

export interface Backup {
  id: string;
  time: string;
  action: string;
  branch: string;
  commit: string;
  subject: string;
}

export type Strategy = 'nothing' | 'fast_forward' | 'merge' | 'rebase';

export interface CommitRef {
  id: string;
  subject: string;
}

export interface Preview {
  /** The state it was made from. See `rehearsed`. */
  seen: string;
  source: string;
  branch: string | null;
  ahead: number;
  behind: number;
  published: number;
  merge_conflicts: string[];
  rebase_steps: number;
  rebase_stop: { step: number; commit: CommitRef; files: string[] } | null;
  rebase_unknown: boolean;
  changed_on_both: string[];
  dirty: boolean;
  incoming: Commit[];
  local: Commit[];
  advice: { strategy: Strategy; reason: string };
}

export type SideRole =
  | 'current_branch'
  | 'incoming_branch'
  | 'rebase_target'
  | 'moved_commit'
  | 'picked_commit'
  | 'before_reverted'
  | 'stashed_changes';

export interface Side {
  role: SideRole;
  name: string | null;
  commit: CommitRef | null;
}

export interface ConflictOverview {
  operation: Operation | null;
  ours: Side;
  theirs: Side;
  files: ConflictEntry[];
}

export interface ConflictBlock {
  type: 'conflict';
  index: number;
  ours: string;
  base: string | null;
  theirs: string;
}

export type Segment = { type: 'common'; text: string } | ConflictBlock;

export interface ConflictFile {
  path: string;
  kind: ConflictKind;
  opaque: boolean;
  segments: Segment[];
  version: string;
}

export interface BlockSuggestion {
  index: number;
  choice: 'ours' | 'theirs' | 'both' | 'custom';
  text: string;
  reason: string;
  confidence: 'high' | 'medium' | 'low';
}

export interface ConflictSuggestion {
  summary: string;
  checks: string[];
  blocks: BlockSuggestion[];
}

export interface Settings {
  interface: InterfaceId;
  theme: Theme;
  motion: Motion;
  language: Language | null;
  commit_language: Language;
  fetch_minutes: number;
  default_provider: string | null;
  /** Offered first for a task. */
  default_agent: 'claude' | 'codex' | null;
  /** Shows what an agent will do with Git, and asks before it happens. */
  rehearse: Rehearsing;
  /** Ask before every action in the view of changes. */
  confirm_changes: boolean;
  guide_done: boolean;
  /** Whether conversations may be read. `null` until the user decided. */
  read_claude: boolean | null;
  read_codex: boolean | null;
  /** Closing the desktop window only hides it. Null: not decided yet. */
  keep_in_tray: boolean | null;
  /** Messages of the system while nobody looks at the window. */
  notify_commits: boolean;
  notify_ci: boolean;
  notify_done: boolean;
  updates: Updates;
  /** Asks in each project whether its agents should get the skill of the program. */
  offer_skill_pack: boolean;
}

/** One of the keys for a provider. It says where the key is, never what it is. */
export interface ProviderKey {
  /** `main` for the first one, `environment` for the one the system gives. */
  id: string;
  /** Empty if it has no name. For the environment, the name of the variable. */
  alias: string;
  place: 'keyring' | 'file' | 'environment';
  used: boolean;
}

export interface Provider {
  id: string;
  name: string;
  base_url: string;
  model: string;
  needs_key: boolean;
  variable: string | null;
  primary: boolean;
  /** Paid by a plan. The user signs in, and there is no key. */
  plan: boolean;
  current_url: string;
  current_model: string;
  /** Of the key in use. */
  key_place: ProviderKey['place'] | null;
  keys: ProviderKey[];
  local: boolean;
  ready: boolean;
}

export type Stage = 'idea' | 'planned' | 'doing' | 'done' | 'dropped';
export type Agent = 'claude' | 'codex';

/** A conversation a card is based on. */
export interface CardSource {
  agent: Agent;
  /** Id of the conversation. */
  talk: string;
  title: string;
  at: string;
  quote: string;
}

export interface Card {
  id: string;
  title: string;
  note: string;
  stage: Stage;
  origin: 'manual' | 'talk' | 'leftover' | 'model' | 'file';
  /** Why it is in its column. `null` for cards of the user. */
  reason: string | null;
  /** What the mark in front of the title says besides the state. */
  labels: string[];
  open_steps: string[];
  sources: CardSource[];
  /** The box in a file of the project, or the whole file if there is no line. */
  file: { path: string; line: number | null; done: number; all: number } | null;
  /** Waits above the columns until the user moves it. */
  unsorted: boolean;
  edited: boolean;
  updated_at: string;
  /** Another card that may be about the same thing. */
  alike: { id: string; title: string; stage: Stage } | null;
}

export interface Board {
  /** Latest first. */
  cards: Card[];
  scanned_at: string | null;
  talks: number;
  overview: { text: string; at: string; left_out: number } | null;
  /** The folder above the project, if conversations were held there. */
  above: { folder: string; talks: number; used: boolean } | null;
  /** Plans and lists in the project, and whether they are read. */
  files: { path: string; used: boolean }[];
}

/** An earlier card, or an earlier request if `card` is `null`. */
export interface Hit {
  card: string | null;
  stage: Stage | null;
  agent: Agent | null;
  title: string;
  quote: string;
  at: string;
}

/** Which picture stands for a project. */
export type LogoChoice = { kind: 'auto' } | { kind: 'language' } | { kind: 'file'; path: string };


export type * from './hosting';
export type * from './signing';
export type * from './skills';
export type * from './wiki';
import type { TaskCheck } from './taskTypes';

export * from './chatTypes';
export * from './moreTypes';
