// What agents do in a project. See `docs/api/openapi.json`.

import type { Agent } from './boardTypes';

/** Tokens. Writing to the cache for an hour costs more than for five minutes. */
export interface Spent {
  /** Without the three from the cache. */
  input: number;
  output: number;
  cache_read: number;
  cache_short: number;
  cache_long: number;
  /** The record does not say how long something is kept in the cache. */
  estimated: boolean;
}

export interface WorkTotals {
  /** Of the project, changed with the tools for it. */
  files: string[];
  commits: string[];
  /** Steps that are done, and all of them. */
  steps: [number, number] | null;
  /** `null` is unknown and not zero. */
  spent: Spent | null;
  /** Billionths of a dollar. */
  cost: number | null;
  /** Answers that are missing in `cost`. */
  unpriced: number;
}

/** A conversation, or a helper of one. */
export interface WorkActor {
  agent: Agent;
  /** Of a helper: the conversation, `:`, and its own id. */
  id: string;
  title: string;
  model: string | null;
  folder: string;
  branch: string | null;
  parent: { actor: string; how: 'helper' | 'instructions' | 'copy' } | null;
  /** `recent`: something happened within an hour, and more is not known. */
  presence: 'busy' | 'idle' | 'recent' | 'quiet';
  began_at: string;
  active_at: string;
  going: boolean;
  /** The step or the command that runs. */
  doing: string | null;
  totals: WorkTotals;
}

export interface WorkView {
  actors: WorkActor[];
  /** Conversations without news for a week, which are not in the list. */
  older: number;
  trashed: number;
}

type Deed =
  | { kind: 'asked'; by: string | null }
  | { kind: 'answered'; model: string }
  | { kind: 'edited'; folder: string | null; path: string }
  | { kind: 'ran'; note: string; background: boolean }
  | { kind: 'committed'; commit: string }
  | { kind: 'started'; title: string; whom: string | null }
  | { kind: 'told'; whom: string | null }
  | { kind: 'called'; server: string; tool: string }
  | { kind: 'loaded'; skill: string }
  | { kind: 'planned'; done: number; all: number }
  | { kind: 'other'; name: string };

/** One thing somebody did. */
export type WorkAct = Deed & {
  id: string;
  actor: string;
  from: string;
  /** `null` if the record does not say when it ended. */
  to: string | null;
  end: 'running' | 'done' | 'failed' | 'stopped' | 'unclear';
  spent: Spent | null;
};

export interface WorkPage {
  actor: WorkActor;
  /** How the conversation begins. Empty for a helper. */
  goal: string;
  steps: { text: string; done: boolean }[];
  /** One that was changed in two work trees is there twice. `elsewhere` is the other one. */
  files: { path: string; elsewhere: string | null }[];
  commits: { id: string; subject: string }[];
  /** The latest ones, in the order of time. */
  acts: WorkAct[];
  total: number;
}
