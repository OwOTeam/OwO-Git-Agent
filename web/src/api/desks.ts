// The desks: who does what, from moment to moment. See `docs/api/openapi.json`.
// All times are seconds since 1970.

import type { Agent } from './boardTypes';
import type { JobCategory, WorkEnd } from './work';

/** `in_line`: its command waits for others to end. `halted`: it rests, and something is left. */
export type DeskState = 'working' | 'in_line' | 'your_turn' | 'done' | 'halted' | 'failed' | 'unclear';

/** Why something failed, as far as the records say so. */
export type DeskWhy = 'limit' | 'login' | 'space' | 'service' | 'unknown';

/** Empty texts mean that the agent said nothing about it. `unfinished`: only a mark in its title, such as `[WIP]`, says that the work goes on. */
export type DeskDoing =
  | { kind: 'thinks' | 'reads' | 'looks_up' | 'plans' | 'shows_plan' | 'wants_permission' | 'cut_off' | 'finished' | 'unfinished' | 'stopped' }
  /** It asked in its own terminal. Whether the user has answered is not known. */
  | { kind: 'asked_you'; about: DeskDoing }
  | { kind: 'edits'; path: string }
  | { kind: 'runs' | 'queues'; note: string; category: JobCategory }
  | { kind: 'calls'; server: string; tool: string }
  | { kind: 'loads'; skill: string }
  | { kind: 'hands_out'; title: string }
  | { kind: 'tells'; whom: string | null }
  | { kind: 'uses'; tool: string }
  | { kind: 'waits_for'; note: string; category: JobCategory | null; count: number }
  | { kind: 'watches'; count: number }
  | { kind: 'asks' | 'asked'; text: string }
  | { kind: 'silent'; since: number }
  | { kind: 'left'; steps: number }
  | { kind: 'broke'; why: DeskWhy; what: string };

/** A stretch of time in which nothing changes. */
export interface DeskSpell {
  from: number;
  /** `null` if it goes on. */
  to: number | null;
  state: DeskState;
  doing: DeskDoing;
  /** The step of its own task list. */
  step: string | null;
  /** Steps that are done, and all of them. */
  steps: [number, number] | null;
}

/** Something that goes on beside it. */
export interface DeskItem {
  id: string;
  name: string;
  /** `null` for a helper. */
  category: JobCategory | null;
  from: number;
  to: number | null;
  end: WorkEnd;
  /** `false` for a command that it waits for itself. It is only here because of the line. */
  beside: boolean;
  /** It waited in the line of this program, from and until. */
  line: [number, number | null] | null;
  /** Seconds it usually takes. */
  usual: number | null;
  helper: string | null;
}

/** A conversation, or a helper of one. */
export interface Desk {
  agent: Agent;
  id: string;
  /** Ids of the older records that it is made of, which something here can still know. */
  before: string[];
  title: string;
  role: string | null;
  is_helper: boolean;
  /** Whom it works for. */
  chief: string | null;
  /** It says that it leads others, or has started conversations. */
  leads: boolean;
  /** So many helpers of its own that have no desk. */
  below: number;
  model: string | null;
  folder: string;
  branch: string | null;
  asked: number[];
  spells: DeskSpell[];
  items: DeskItem[];
  /** Its hooks say at once what it does. Otherwise it is some seconds old. */
  live: boolean;
}

export type DeskEventKind = 'handed_out' | 'told' | 'returned' | 'asked' | 'broke' | 'merged' | 'cut_off';

/** Something passed from one desk to another. */
export interface DeskEvent {
  id: string;
  at: number;
  kind: DeskEventKind;
  from: string;
  to: string | null;
  title: string;
}

/** What only the user can do. */
export type DeskNeed = { who: string; from: number; to: number | null } & (
  | { why: 'question'; text: string }
  | { why: 'plan' | 'permission' }
  | { why: 'unanswered'; about: DeskDoing }
  | { why: 'failed'; cause: DeskWhy; what: string }
  | { why: 'long'; what: string }
  | { why: 'clash'; with: string }
);

export interface DesksView {
  /** Id of the project, also if a work tree is open. */
  project: string;
  desks: Desk[];
  events: DeskEvent[];
  needs: DeskNeed[];
  /** The user follows agents here, so there can be news at any moment. */
  followed: boolean;
}

/** What was said at one desk. Every text is short and without secrets. */
export interface DeskPage {
  /** Empty if nobody but the user asked for it. */
  task: string;
  said: { at: string; text: string }[];
  /** The words of the events, by their ids. */
  letters: Record<string, string>;
  commits: { id: string; subject: string }[];
  /** An older version of the agent did not say of each command whether it was in the background. */
  jobs_unsaid: boolean;
}
