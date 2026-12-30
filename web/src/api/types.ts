// Mirrors `docs/api/openapi.json`. The browser tests check real answers
// against that file.

import type { Leaked } from './leaks';
import type { Inside, Step, SubmoduleSides } from './submodules';
import type { Label, Updates } from './moreTypes';

export type * from './agentModels';
export type * from './batches';
export type * from './feedback';
export type * from './taskTypes';
export type * from './taskModels';
import type { AgentModels } from './agentModels';
import type { Rehearsing, TaskCheck } from './taskTypes';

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
export type AgentPolicy = 'ask' | 'allow';

export interface Project {
  id: string;
  path: string;
  name: string;
  group: string;
  pinned: boolean;
  ai_policy: AiPolicy;
  /** Whether tasks may be given to an agent. */
  agent_policy: AgentPolicy;
  logo: LogoChoice;
  /** Folder with the wiki. Null: it is looked for. */
  wiki: string | null;
  /** Answers questions about this project. Null: the usual model. */
  /** Whether agents get the skill of the program here. Null: not decided. */
  skill_pack: boolean | null;
  chat_model: ModelChoice | null;
  /** Runs after a task of an agent. */
  check: TaskCheck | null;
  /** Models of the agents here. Missing: the settings decide. */
  agent_models?: AgentModels;
}

export interface ModelChoice {
  provider: string;
  model: string;
}

export type OperationKind = 'merge' | 'rebase' | 'cherry_pick' | 'revert';

export interface Summary {
  id: string;
  error: string | null;
  head: string | null;
  branch: string | null;
  upstream: string | null;
  upstream_gone: boolean;
  has_remotes: boolean;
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
  /** The project names other repositories that belong into it. */
  submodules: boolean;
  fetched_at: string | null;
  fetch_error: string | null;
  leaks: Leaked;
  /** Something is being fetched, pulled or pushed for the user, see `transfers.ts`. */
  transferring: boolean;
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
  /** Set if this is a submodule and not a file. */
  submodule?: Inside;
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
  /** Somebody may have solved conflicts in it. Aborting loses that. */
  resolved: boolean;
}

export interface Status {
  head: string | null;
  branch: string | null;
  upstream: string | null;
  upstream_gone: boolean;
  has_remotes: boolean;
  ahead: number;
  behind: number;
  stashes: number;
  staged: FileChange[];
  unstaged: FileChange[];
  conflicts: ConflictEntry[];
  operation: Operation | null;
  merge_title?: string;
  /** The project names some. Whether they are there takes longer to find out. */
  submodules: boolean;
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
  /** It is no file, but a submodule at another commit. */
  submodule?: Step | null;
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

export interface Elsewhere {
  id: string;
  path: string;
  /** The folder is gone, and only Git still remembers it. */
  missing: boolean;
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
  /** Another folder of the repository in which it is open. Git allows only one. */
  elsewhere: Elsewhere | null;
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

export interface CommitCount {
  commits: number;
  /** Older commits were never downloaded, so there are at least this many. */
  shallow: boolean;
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
  merge_files: FileChange[];
  rebase_steps: number;
  rebase_stop: { step: number; commit: CommitRef; files: string[] } | null;
  rebase_unknown: boolean;
  changed_on_both: string[];
  /** Have to be updated afterwards. */
  submodules: Step[];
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
  /** Only for a submodule. It is one of the opaque ones. */
  submodule: SubmoduleSides | null;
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
  /** Where a project does not say anything else. Missing: nothing is decided. */
  agent_models?: AgentModels;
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
  /** Pushed secrets, also while somebody looks at the window. */
  notify_leaks: boolean;
  /** Looks for secrets in what is already committed. */
  check_history: boolean;
  updates: Updates;
  /** Asks in each project whether its agents should get the skill of the program. */
  offer_skill_pack: boolean;
  /** Gets pictures from the internet that a document mentions. */
  online_pictures: boolean;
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
  /** The user has given it this name. */
  named: boolean;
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
  /** The keyring does not say right now whether there is a key. That is not the same as none. */
  key_unread: boolean;
  keys: ProviderKey[];
  local: boolean;
  /** `local` without this is the own network. */
  this_computer: boolean;
  /** Configured, even when a request would fail. */
  set_up: boolean;
  ready: boolean;
}

/** Which picture stands for a project. */
export type LogoChoice = { kind: 'auto' } | { kind: 'language' } | { kind: 'file'; path: string };

export type * from './boardTypes';
export type * from './hosting';
export type * from './signing';
export type * from './skills';
export type * from './wiki';

export * from './chatTypes';
export * from './moreTypes';
export * from './usageTypes';
export type * from './work';
