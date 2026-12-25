import type { GitOperation, Rehearsal } from './types';

/** What the picture of the history does not say. */
export type RequestWarning = 'published' | 'overwrites' | 'deletes_there' | 'discards' | 'final';

/** How a request ended, or `waiting`. */
export type RequestEnding = 'waiting' | 'done' | 'failed' | 'refused' | 'expired' | 'withdrawn' | 'not_possible';

export interface Requests {
  /** Goes up with every change. */
  version: number;
  requests: GitRequest[];
}

/** An agent outside of this program asks for a Git command. */
export interface GitRequest {
  id: string;
  /** Its line in the list of what agents did. */
  visit: number;
  /** What the agent calls itself. Nobody has checked it. */
  name: string | null;
  /** Id of the project. */
  project: string;
  project_name: string;
  branch: string | null;
  /** Name of the work tree, if it is not the main folder. */
  tree: string | null;
  /** Where in it the command runs, if not at the top. */
  folder: string | null;
  operation: GitOperation;
  command: string;
  warnings: RequestWarning[];
  /** Null if the user does not want to see it. */
  rehearsal: Rehearsal | null;
  /** Counts how often it was shown. An answer names what it is about. */
  round: number;
  /** The project changed after the user agreed, so this is another question. */
  changed: boolean;
  /** The user agreed, and it is being carried out. */
  working: boolean;
  ends: string;
}

/** `never`: and the agent may not ask again in this project. */
export type RequestDecision = 'agree' | 'no' | 'never';
