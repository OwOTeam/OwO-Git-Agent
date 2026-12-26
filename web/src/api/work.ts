// What agents do in a project. See `docs/api/openapi.json`.

import type { Agent } from './boardTypes';
import type { DeskDoing, DeskState } from './desks';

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

export type WorkEnd = 'running' | 'done' | 'failed' | 'stopped' | 'unclear';

/** What kind of work a command is, by its programs. */
export type JobCategory = 'test' | 'build' | 'download' | 'service' | 'wait' | 'other';

/** A command in the background. */
export interface WorkJob {
  id: string;
  /** What the agent says about it, or nothing. */
  note: string;
  category: JobCategory;
  /** It also waits, and nobody can say for how long. */
  waits: boolean;
  /** Without its secrets. */
  command: string;
  from: string;
  to: string | null;
  end: WorkEnd;
  /** `null` as long as it runs, and if nothing says when it ended. */
  seconds: number | null;
}

export interface JobTime {
  category: JobCategory;
  /** So many commands, and how many of them are not over yet. */
  count: number;
  running: number;
  /** What ran at the same time counts once. */
  seconds: number;
  /** All of them one after the other. */
  added: number;
  waits: boolean;
  /** Began without an end, and not counted. */
  unclear: number;
}

/** A conversation, or a helper of one. */
export interface WorkActor {
  agent: Agent;
  /** Of a helper: the conversation, `:`, and its own id. */
  id: string;
  /** Ids of the older records it is made of. A card can still name one of them. */
  before: string[];
  title: string;
  model: string | null;
  folder: string;
  branch: string | null;
  parent: { actor: string; how: 'helper' | 'instructions' | 'copy' } | null;
  /** `asks`: the user has to allow the next step. `recent`: something happened within an hour, and more is not known. */
  presence: 'busy' | 'asks' | 'idle' | 'recent' | 'quiet';
  began_at: string;
  active_at: string;
  going: boolean;
  /** The step or the command that runs. `null` at rest. */
  doing: string | null;
  /** How a helper came out, as far as its conversation says so. */
  end: WorkEnd | null;
  /** So many commands in the background and helpers, by their end. */
  beside: Record<WorkEnd, number>;
  totals: WorkTotals;
  /** Only in detail. In the list, nobody is. */
  archived: boolean;
  /** What its hook says. `null` if it is not followed right now. */
  hook: 'asks' | 'goes' | null;
  /** `null` as long as it is at work. */
  outcome: WorkOutcome | null;
}

/** How the last turn came out, always the same as at its desk. It is about the last thing that was asked for. */
export interface WorkOutcome {
  state: Exclude<DeskState, 'working' | 'in_line'>;
  doing: DeskDoing;
  /** The user has something to do about it, and still can. */
  waits: boolean;
}

/** What two conversations have in common although no record says so. */
export interface WorkBond {
  between: [WorkEndpoint, WorkEndpoint];
  /** Both are worked on now, and one can spoil what the other one does. */
  clash: boolean;
  /** Changed by both in the same folder. */
  files: string[];
  /** Changed by each of them in a work tree of its own. */
  apart: string[];
  branch: string | null;
  /** The ids of cards. */
  cards: string[];
}

type WorkEndpoint = Pick<WorkActor, 'agent' | 'id'>;

/** Whose work is read: with news within an hour, within a week, or everybody's. */
export type Lately = 'now' | 'week' | 'all';

export interface WorkView {
  actors: WorkActor[];
  /** Those that disturb each other come first, then those with the most in common. */
  bonds: WorkBond[];
  /** The commands in the background that began within a week, by category. */
  week: JobTime[];
  /** Conversations without news for longer, which are not in the list. */
  older: number;
  trashed: number;
  /** Those in the archive, whenever they were held. */
  archived: number;
}

export interface TimeSpan {
  from: string;
  to: string;
}

/** One conversation in the course of time, with its helpers. */
export interface TimeRow {
  title: string;
  going: boolean;
  agent: Agent;
  id: string;
  /** Without breaks of up to ten minutes. */
  busy: TimeSpan[];
  /** The parts of `busy` in which it was in the way of another one. */
  clashes: { agent: Agent; id: string; times: TimeSpan[] }[];
}

export interface Timeline {
  rows: TimeRow[];
}

type Deed =
  | { kind: 'asked'; by: string | null }
  | { kind: 'answered'; model: string }
  | { kind: 'edited'; folder: string | null; path: string }
  | { kind: 'ran'; note: string; background: boolean; category: JobCategory; waits: boolean }
  /** `branch` is null if none was checked out. */
  | { kind: 'committed'; commit: string; branch: string | null }
  | { kind: 'started'; title: string; whom: string | null; helper: boolean }
  | { kind: 'told'; whom: string | null }
  | { kind: 'called'; server: string; tool: string }
  | { kind: 'loaded'; skill: string }
  /** `step` is the one it is at. */
  | { kind: 'planned'; done: number; all: number; step: string | null }
  /** It asks the user something, or shows a plan. The words are not in here. */
  | { kind: 'questioned' }
  | { kind: 'other'; name: string };

/** One thing somebody did. */
export type WorkAct = Deed & {
  id: string;
  actor: string;
  from: string;
  /** `null` if the record does not say when it ended. */
  to: string | null;
  end: WorkEnd;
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
  /** What runs comes first, and then the latest. At most 200. */
  jobs: WorkJob[];
  /** How long all of them took, by category. */
  took: JobTime[];
  /** There can be more: an older version of the agent did not say of each command whether it was in the background. */
  jobs_unsaid: boolean;
  /** The latest ones, in the order of time. */
  acts: WorkAct[];
  total: number;
}
