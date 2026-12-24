/** Types for looking back, for remotes, conversations, terminals and people. */
import type { Agent, ChatMessage, Commit, FileChange } from './types';

/** A branch or tag that points at a commit. */
export interface Label {
  kind: 'branch' | 'remote' | 'tag';
  name: string;
  current: boolean;
}

export interface Blame {
  blocks: {
    /** `null` for lines that are not committed yet. */
    commit: string | null;
    author: string;
    date: string;
    subject: string;
    first: number;
    lines: string[];
  }[];
  cut: boolean;
}

/** Where HEAD was before. */
export interface ReflogStep {
  commit: string;
  date: string;
  action: string;
  detail: string;
  subject: string;
}

/** What one branch has that another does not. */
export interface Comparison {
  ahead: number;
  behind: number;
  commits: Commit[];
  files: FileChange[];
}

export interface Unpublished {
  head: string;
  /** Oldest first. */
  commits: Commit[];
  more: boolean;
}

export interface TidyStep {
  commit: string;
  action: 'keep' | 'join' | 'drop';
  message?: string | null;
}

export interface Remote {
  name: string;
  url: string;
  push_url: string | null;
  hides_password: boolean;
}

/** Part of a conversation with an agent, for reading only. */
export interface TalkPage {
  title: string;
  updated_at: string;
  messages: { role: 'user' | 'agent'; at: string; text: string; tools: { name: string; count: number }[] }[];
  first: number;
  total: number;
}

export interface TerminalInfo {
  id: string;
  running: boolean;
}

export type Outcome = { result: 'done' | 'conflicts' };

/** A project on GitHub: who can see it, and whose it is. */
export interface Standing {
  /** Of the project. */
  id: string;
  owner: string;
  name: string;
  private: boolean;
  /** `own` includes organizations the account runs. `null`: GitHub does not tell. */
  relation: 'own' | 'organization' | 'external' | null;
  /** `owner/name` of the repository it was copied from. */
  fork_of: string | null;
}

export interface Week {
  /** The Monday, such as `2026-12-21`. */
  start: string;
  commits: number;
  added: number;
  removed: number;
}

export interface Person {
  name: string;
  emails: string[];
  commits: number;
  added: number;
  removed: number;
  /** Only weeks with commits, oldest first. */
  weeks: Week[];
}

export interface Contributors {
  people: Person[];
  /** How many are not listed. */
  others: number;
  commits: number;
}

/** What a browser tells about something that was dropped, never the path. */
export interface Dropped {
  name: string;
  folder: boolean;
  size?: number;
  /** Milliseconds since 1970. */
  modified?: number;
  children?: Dropped[];
}

export interface Place {
  path: string;
  /** Top folder of the repository that contains it. */
  repository: string | null;
}

export interface ChatSummary {
  id: string;
  title: string;
  updated_at: string;
  archived: boolean;
  /** How many. */
  messages: number;
}

export interface Chat extends Omit<ChatSummary, 'messages'> {
  created_at: string;
  messages: ChatMessage[];
}

/** The answer, and the conversation it was added to. */
export interface Answered {
  chat: ChatSummary;
  text: string;
}

/** Conversations of an agent on this computer. Counted, not read. */
export interface TalkSource {
  agent: Agent;
  folder: string | null;
  /** The agent was used here. */
  found: boolean;
  talks: number;
}

/** A file or folder in an archive. */
export interface ArchiveEntry {
  path: string;
  size: number;
  folder: boolean;
  /** Its content needs a password. */
  locked: boolean;
  /** The same for the same content. Null where only the password would tell. */
  checksum: string | null;
}

export interface ArchiveListing {
  kind: 'zip' | '7z' | 'tar' | 'gz' | 'bz2' | 'xz' | 'zst';
  entries: ArchiveEntry[];
  truncated: boolean;
  /** Some content cannot be read without the password. */
  locked: boolean;
}
