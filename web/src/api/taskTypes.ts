// Tasks for agents. Part of `types.ts`, which mirrors the contract.

import type { RoutedTask, TaskRoute } from './taskModels';
import type { AgentModel, Credits } from './agentModels';
import type { PaceOutlook } from './pace';
import type { Step, Unpushed } from './submodules';
import type { Agent, FileChange } from './types';
import type { Tokens } from './usageTypes';
import type { SecretKind } from './secrets';

export type TaskPermission = 'plan' | 'manual' | 'auto' | 'full';
export type TaskState = 'working' | 'asking' | 'ready' | 'stopped' | 'failed' | 'accepted' | 'discarded';

export interface TaskSummary extends RoutedTask {
  id: string;
  title: string;
  agent: Agent;
  state: TaskState;
  branch: string | null;
  updated_at: string;
}

/** A command that says whether the work is good, such as the tests. */
export interface TaskCheck {
  command: string;
  /** How often the agent may try again after a failure. */
  rounds: number;
}

export interface NewTask {
  route?: TaskRoute;
  seen_route?: string;
  agent: Agent;
  permission: TaskPermission;
  /** Works in a new folder on a new branch. */
  tree: boolean;
  push: boolean;
  /** Null: the project and the settings decide. */
  model: AgentModel | null;
  /** What they decide, as it was on screen. The service refuses if that has changed. */
  seen_model: AgentModel | null;
  text: string;
  check: TaskCheck | null;
  /** The card of the board that it is about. */
  card: string | null;
}

export type TaskStep =
  | { kind: 'user' | 'agent'; text: string }
  | { kind: 'tool'; id: string; name: string; about: string; outcome: 'running' | 'done' | 'failed' | 'refused' }
  | { kind: 'request'; id: string; name: string; about: string; allowed: boolean | null; unanswered: boolean }
  | { kind: 'git'; id: string; operation: GitOperation; command: string; rehearsal: Rehearsal; allowed: boolean | null; unanswered: boolean }
  | { kind: 'check'; command: string; output: string; outcome: 'running' | 'done' | 'failed' | 'refused' }
  | { kind: 'problem'; code: string; detail: string };

export interface CommandDisplay {
  shell: 'PowerShell' | 'cmd' | 'bash' | 'zsh' | 'sh';
  /** The shell executable and its options. */
  launcher: string;
  script: string;
}

export interface CommandOutput {
  /** The masked end of the output. */
  text: string;
  /** The command succeeded and reported error output. */
  stderr?: boolean;
}

export const GIT_OPERATIONS = [
  'stage', 'files', 'commit', 'merge', 'rebase', 'pick', 'revert', 'reset', 'restore',
  'switch', 'branch', 'tag', 'stash', 'fetch', 'pull', 'push', 'clean', 'other',
] as const;
export type GitOperation = (typeof GIT_OPERATIONS)[number];

export interface TouchedFile {
  /** A letter, `U` for a file Git does not know. */
  kind: string;
  path: string;
}

export interface HistoryPicture {
  /** Newest first. */
  dots: { id: string; parents: string[]; subject: string; from: string | null }[];
  pointers: { name: string; commit: string }[];
  head: string | null;
  branch: string | null;
  /** The first 200 at most. */
  unstaged: TouchedFile[];
  staged: TouchedFile[];
  /** All of them. 0 in previews that an older version has kept. */
  unstaged_total: number;
  staged_total: number;
}

/** What Git ignores in the folder of a task, without what can be made again. */
export interface IgnoredFiles {
  /** The first 20 at most. A folder stands for everything in it. */
  paths: string[];
  total: number;
  /** What was seen. Sent back when somebody agrees to lose it. */
  state: string;
}

/** What a Git command will do, seen before it happens. */
export interface Rehearsal {
  before: HistoryPicture;
  after: HistoryPicture;
  /** The first 200 at most. */
  files: TouchedFile[];
  files_total: number;
  deleted_total: number;
  /** Tags that a push sends (A), replaces (M) or deletes (D) on the remote. No picture shows them. */
  tags: TouchedFile[];
  conflicts: string[];
  fails: string | null;
  unknown: 'starts_programs' | 'too_large' | 'unfamiliar' | 'out_of_sight' | 'elsewhere' | 'line' | 'failed' | null;
  /** What looks like a secret in what is committed or pushed: where, never what. */
  secrets: Traces | null;
  /** The project notes other commits afterwards. The folders stay as they are. */
  submodules: Step[];
  /** After a push, others would look for commits that are only here. */
  unpushed: Unpushed[];
}

export interface Traces {
  places: { path: string; line: number | null; kind: SecretKind }[];
  more: number;
  /** Nothing could be checked. */
  failed: boolean;
}

export interface Rehearsing {
  on: boolean;
  /** Operations that are carried out at once. */
  without: GitOperation[];
}

export interface Task extends RoutedTask {
  id: string;
  title: string;
  agent: Agent;
  permission: TaskPermission;
  push: boolean;
  /** What it is started with. Null: the agent decides. */
  model: string | null;
  effort?: string;
  /** What it really works with, as far as the agent says so. */
  works?: AgentModel;
  state: TaskState;
  created_at: string;
  updated_at: string;
  tree: { folder: string; branch: string } | null;
  beginning: { files: string; head: string | null; branch: string | null };
  conversation: string | null;
  steps: TaskStep[];
  /** Shell details, keyed by zero-based step index. */
  command_displays?: Record<string, CommandDisplay>;
  /** Command diagnostics, keyed by zero-based step index. */
  command_outputs?: Record<string, CommandOutput>;
  tokens: Tokens;
  /** What the agent itself counts for the whole conversation. */
  counted?: Tokens;
  check: TaskCheck | null;
  tries: number;
}

export interface TaskChanges {
  /** The state that was compared. Differences of single files refer to it. */
  now: string;
  files: FileChange[];
}

/** What is left of the subscription an agent is signed in with. */
export interface Plan {
  agent: Program;
  name: string;
  installed: boolean;
  signed_in: boolean;
  subscription: boolean;
  /** Which one, in the words of the provider, such as `plus`. */
  kind: string | null;
  /** The ChatGPT account that answers questions is the same one. */
  with_chatgpt: boolean;
  /** The user sends the requests to another address. */
  gateway: boolean;
  watched: boolean;
  /** Percent. */
  threshold: number;
  own_threshold: boolean;
  /** Percent kept back for the user, for five hours and for a week. */
  keep_session: number;
  keep_week: number;
  stop_at_reserve: boolean;
  /** One exception for the whole agent, expiring at this reset. */
  allowed_until: string | null;
  /** Only a fresh reading of a limit for the whole subscription. */
  reserve: Reserve | null;
  hold_connected: boolean;
  windows: PlanWindow[];
  /** Null: there are none, or nobody says so. */
  credits: Credits | null;
  checked_at: string | null;
  error: string | null;
}

export interface Reserve {
  minutes: number;
  keep: number;
  left: number;
  resets_at: string;
  expires_at: string;
  seen: boolean;
}

export interface PlanChange {
  watched?: boolean;
  threshold?: number | null;
  keep_session?: number;
  keep_week?: number;
  stop_at_reserve?: boolean;
  allow_until_reset?: boolean;
  /** What the user saw, also when agreeing to go beyond the reserve. */
  seen_reset?: string;
}

export interface PlanWindow {
  /** Length of the period. */
  minutes: number | null;
  /** Set if it is only for one model. */
  scope: string | null;
  /** Percent. */
  left: number;
  level: 'ok' | 'low' | 'empty';
  resets_at: string | null;
  /** Whether it lasts until then. */
  pace: PaceOutlook;
}

/** Programs that can be connected or inspected beside the two task agents. */
export type Program = 'claude' | 'codex' | 'antigravity';

export interface ConnectedTools {
  agent: Program;
  /** Whether the agent is on this computer. */
  installed: boolean;
  connected: boolean;
  /** Seconds the user has to answer a request of this agent. */
  waits: number | null;
  /** It gives up too early, or does not say when. That can be changed. */
  is_hasty: boolean;
}
