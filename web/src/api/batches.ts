// Several pieces of work, one after the other. Part of `types.ts`, which mirrors the contract.

import type { AgentModel } from './agentModels';
import type { TaskRoute } from './taskModels';
import type { TaskPermission, TaskState } from './taskTypes';
import type { Agent } from './types';

/** Nobody is there to be asked, so a batch never has all permissions. */
export type BatchPermission = Extract<TaskPermission, 'manual' | 'auto'>;
export type BatchDifficulty = 'easy' | 'medium' | 'hard';

export interface BatchAssignee {
  /** Follows from the route, if there is one. */
  agent: Agent;
  route: TaskRoute | null;
  /** Null: the project and the settings decide. */
  model: AgentModel | null;
}

export interface BatchCheck {
  command: string;
  rounds: number;
  /** A model has written it, not the user. */
  suggested: boolean;
  /** Only a start can set this. Ignored in a request. */
  seen: boolean;
}

/** As it was written, to be edited and sent back. For reading there is `shown`. */
export interface BatchItem {
  /** Chosen by whoever adds the item. It stays when the list is sorted. */
  id: number;
  title: string;
  what: string;
  done_when: string;
  files: string[];
  /** Items that have to be done before. */
  after: number[];
  difficulty: BatchDifficulty | null;
  who: BatchAssignee;
  why: string;
  check: BatchCheck | null;
  /** False: it stays in the list and is not done. */
  chosen: boolean;
}

export interface BatchInput {
  title: string;
  request: string;
  permission: BatchPermission;
  push: boolean;
  /** 1 to 5 tasks at the same time. */
  at_once: number;
  /** 8 at most. */
  items: BatchItem[];
}

export type BatchEnd = 'stopped' | 'failed' | 'discarded' | 'removed';

/** Why the user has to decide. */
export type BatchReason =
  | { reason: 'before'; item: number; how: BatchEnd }
  | { reason: 'own'; how: BatchEnd }
  /** `code` is the name of an error, such as `agent_reserve_reached`. */
  | { reason: 'problem'; code: string; detail: string }
  | { reason: 'stopped' | 'interrupted' };

export type BatchStanding =
  | { state: 'left' | 'open' | 'queued' | 'working' | 'done' }
  | { state: 'waits'; on: number[] }
  /** Those are accepted, but the project does not have their commits yet. */
  | { state: 'merge'; on: number[] }
  /** Nothing begins by itself while the branch of a task is checked out, or a merge is not finished. */
  | { state: 'paused'; by: 'task_branch' | 'operation' }
  | { state: 'yours'; asks: boolean }
  /** Accepted. The project does not have it yet. */
  | { state: 'taken' }
  | { state: 'held'; why: BatchReason };

export interface BatchItemView {
  item: BatchItem;
  shown: {
    title: string;
    what: string;
    done_when: string;
    files: string[];
    why: string;
    check: string | null;
  };
  standing: BatchStanding;
  /** Settled at the start. */
  model: AgentModel | null;
  task: { id: string; title: string; state: TaskState; branch: string | null } | null;
  /** What the project has to get. Null: not accepted yet, or nothing was changed. */
  commit: string | null;
}

export interface Batch {
  id: string;
  /** Sent back with every change, so that an old page is noticed. */
  version: number;
  title: string;
  request: string;
  /** For reading: hidden letters have a sign, and secrets are covered. */
  request_shown: string;
  permission: BatchPermission;
  push: boolean;
  at_once: number;
  /** `interrupted`: the program was closed, and nothing goes on by itself. */
  phase: 'new' | 'going' | 'stopped' | 'interrupted';
  items: BatchItemView[];
  /** An order that nobody has asked for: both items change `path`. */
  behind: { item: number; after: number; path: string }[];
  created_at: string;
  updated_at: string;
}

export interface BatchStart {
  version: number;
  /** Only this one, at once. Null: everything in its order, but nothing with `batch_start_unknown`. */
  item: number | null;
  /** What was on screen when the user pressed "start". */
  seen: {
    item: number;
    /** `shown.check`. Needed for a suggested command. */
    check?: string | null;
    /** What the project and the settings decide, if nothing was chosen. */
    model?: AgentModel | null;
    /** `seen_route` of the preview. Needed for a route. */
    route?: string | null;
  }[];
}
