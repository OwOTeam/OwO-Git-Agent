/** The line in which heavy work waits, also that of programs in a terminal. */
export interface QueueView {
  /** What runs goes on, but nothing new starts. */
  paused: boolean;
  /** So many may run side by side, if the computer can carry them. */
  places: number;
  /** What runs, then the others in the order in which they start. */
  entries: QueueEntry[];
}

/** `check`: runs after a task, to see whether it is right. */
export type QueueWho = 'terminal' | 'claude' | 'codex' | 'check';
/** `gave_way`: runs for so long that the others no longer wait for it. `ending`: cancelled, but it has not ended yet. */
export type QueueState = 'running' | 'gave_way' | 'ending' | 'waiting' | 'lacks_space';

/** All times are lengths in seconds. */
export interface QueueEntry {
  id: number;
  /** Without secrets, and cut if it is long. Only to be read. */
  command: string;
  project: string;
  folder: string;
  branch: string | null;
  who: QueueWho;
  /** `asked`: the user has put it first. */
  importance: 'asked' | 'blocking' | 'normal' | 'later';
  state: QueueState;
  waited: number;
  ran: number | null;
  /** How long it will take, if it has run before. */
  expected: number | null;
  /** How many are before it. */
  ahead: number;
  /** Null if nobody can tell. */
  starts_in: number | null;
  /** It has waited for two hours, so it goes before the others of the same importance. */
  overdue: boolean;
}
