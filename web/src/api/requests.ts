import type { Agent, GitOperation, Rehearsal } from './types';
import type { AskPayer } from './talkAsks';

/** What the picture of the history does not say. */
export type RequestWarning = 'published' | 'overwrites' | 'deletes_there' | 'discards' | 'final';

/**
 * How a request ended, or `waiting`. `allowed` and `unsaved` are only for what an
 * agent runs itself: after a yes, or not at all because there was no backup.
 */
export type RequestEnding = 'waiting' | 'done' | 'failed' | 'refused' | 'expired' | 'withdrawn' | 'not_possible' | 'allowed' | 'unsaved';

export interface Requests {
  /** Goes up with every change. */
  version: number;
  requests: GitRequest[];
  reads: ReadRequest[];
}

export type ReadDecision = 'allow' | 'local_only' | 'no' | 'once' | 'project';

export type SharingLevel = 'first' | 'each' | 'read' | 'ask';
export type SharingSetting = Exclude<SharingLevel, 'read'>;

/** The global default applies to projects without an individual choice. */
export interface Sharing {
  all: SharingLevel;
  projects: Partial<Record<string, SharingLevel>>;
  /** Projects with temporary access or a pending or running conversation request. */
  active: string[];
}

export type SharingChange = { level: SharingSetting } | { project: string; level: SharingSetting | null };

/** Names are self-reported, null if not given. */
interface ReadRequestBase {
  id: string;
  project: string;
  project_name: string;
  agents: (string | null)[];
  ends: string;
}

/** Sharing fields are present only when the request names a conversation. */
export type ReadRequest = ReadRequestBase & ({
  talk?: never;
  ask?: never;
  level?: never;
  above?: never;
  lasting?: never;
} | {
  talk: { agent: Agent; id: string; title: string };
  ask?: { question: string; payer: AskPayer; talk_tokens: number | null };
  level: SharingLevel;
  above: boolean;
  lasting: boolean;
});

/** An agent outside of this program asks for a Git command, or its hook holds one. */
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
  /** The one that matters most, if there are several. */
  operation: GitOperation;
  /** The whole line, if the agent runs it itself. */
  command: string;
  /** After a yes, the agent runs it in its own terminal, and not this program. */
  held: boolean;
  /** The line starts other programs, too. */
  others: boolean;
  /** Only the terminal knows in which folder a part of it runs. */
  lost: boolean;
  /** Commands of Git that come after what the preview shows. */
  unseen: string[];
  warnings: RequestWarning[];
  /** Null if the user does not want to see it. */
  rehearsal: Rehearsal | null;
  trouble: Trouble | null;
  /** What the same line does in other projects or work trees. The answer is about all of it. */
  also: RequestPart[];
  /** Counts how often it was shown. An answer names what it is about. */
  round: number;
  /** The project changed after the user agreed, so this is another question. */
  changed: boolean;
  /** The user agreed, and it is being carried out. */
  working: boolean;
  ends: string;
}

/** Why there is no preview although there should be one. */
export interface Trouble {
  /** Name of the error. */
  code: string;
  detail: string;
}

/** The same as in the request itself, for a further project. */
export interface RequestPart extends Pick<GitRequest, 'project' | 'project_name' | 'branch' | 'tree' | 'folder' | 'operation' | 'unseen' | 'rehearsal' | 'trouble'> {
  /** Only its own commands, each on a line. */
  command: string;
}

/** `never`: and the agent may not ask again in this project. Not for what a hook holds. */
export type RequestDecision = 'agree' | 'no' | 'never';
