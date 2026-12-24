import type { SecretKind } from './secrets';

/** Secrets in what is already committed. The secret itself never comes here. */
export interface LeaksView {
  looked_at: string | null;
  fetched_at: string | null;
  busy: boolean;
  /** Null if nothing is left to look at. */
  progress: { done: number; total: number } | null;
  /** Why it could not be finished, as an error code. */
  failure: string | null;
  /** The older commits are not on this computer. */
  shallow: boolean;
  unread: string[];
  /** The most urgent first. */
  leaks: Leak[];
  more: number;
}

/** Who can have read it. */
export type Reach = 'local' | 'private' | 'unknown' | 'public';
export type LeakAnswer = 'open' | 'later' | 'replaced' | 'not_secret';

export interface Leak {
  id: string;
  kind: SecretKind;
  service: string | null;
  hint: string;
  certain: boolean;
  reach: Reach;
  answer: LeakAnswer;
  places: LeakPlace[];
  more_places: number;
  /** In the last commit. Null if nobody could tell. */
  still_there: boolean | null;
  /** Where it can be replaced. */
  page: string | null;
}

export interface LeakPlace {
  commit: string;
  path: string;
  line: number | null;
  date: string | null;
}

/** For the list of projects: pushed secrets that are not replaced. */
export interface Leaked {
  urgent: number;
  /** Without those put off until tomorrow. */
  pressing: number;
  /** The user should hear about it now. */
  due: boolean;
}

export interface Alarm {
  project: string;
  title: string;
  text: string;
}

/** What GitHub does by itself. Null where it does not tell this account. */
export interface Protection {
  private: boolean;
  scanning: boolean | null;
  push_protection: boolean | null;
  settings: string;
}
