/** Types for looking back, for remotes, conversations, terminals and people. */
import type { Agent, ChatMessage, Commit, FileChange, Used } from './types';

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
  source: AnswerSource;
  used: Used[];
}

/** What went to a model and came back. The first three do not overlap. */
export interface Tokens {
  input: number;
  cached: number;
  cache_write: number;
  output: number;
}

/** Costs and prices are billionths of a dollar; prices are for one token. */
export type Price = Tokens;

export interface AnswerSource {
  provider: string;
  model: string;
  /** On this computer or in the own network, so it costs nothing. */
  local: boolean;
  tokens: Tokens | null;
  /** Null if the price is not known. */
  cost: number | null;
}

export interface UsageSum {
  requests: number;
  /** Includes `cached`. */
  input: number;
  cached: number;
  output: number;
  cost: number;
  /** Requests that are missing in `cost`. */
  unpriced: number;
}

export interface ModelUsage extends UsageSum {
  provider: string;
  model: string;
  local: boolean;
  price: Price | null;
  own_price: boolean;
}

export type AiFeature = 'commit_message' | 'conflict' | 'integration' | 'chat' | 'board' | 'rewrite' | 'test';

export interface Usage {
  /** First and last day, such as `2026-12-24`. */
  from: string;
  to: string;
  total: UsageSum;
  /** Only days with a request. */
  days: (UsageSum & { day: string })[];
  /** Most expensive first, like the lists below. */
  models: ModelUsage[];
  /** The id is empty where it was not about a project, the name null if the project is gone. */
  projects: (UsageSum & { id: string; name: string | null })[];
  features: (UsageSum & { feature: AiFeature })[];
  prices_checked: string;
}

/** What happened to the credit of one key in one currency, in billionths of it. */
export interface DayCredit {
  provider: string;
  name: string;
  key: string;
  alias: string;
  /** The provider said so. Otherwise worked out from the usage on this computer. */
  reported: boolean;
  currency: string;
  before: number;
  after: number;
  used: number;
  added: number;
}

export interface UsageDay {
  usage: Usage;
  /** Only what is known about this day. */
  credit: DayCredit[];
}

/** Conversations of an agent on this computer. Counted, not read. */
export interface TalkSource {
  agent: Agent;
  folder: string | null;
  /** The agent was used here. */
  found: boolean;
  talks: number;
}

/** For files whose content is not shown. */
export interface FileFacts {
  /** In bytes. */
  size: number;
  /** Null where it was not asked for. */
  md5: string | null;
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

/** The credit of one key in one currency. Amounts are billionths of the currency. */
export interface Quota {
  provider: string;
  name: string;
  /** Id and name of the key. The name is empty if it has none. */
  key: string;
  alias: string;
  /** The key is the one that requests are made with. */
  used: boolean;
  /** Asked from the provider. Otherwise worked out from what was used here. */
  reported: boolean;
  watched: boolean;
  currency: string;
  start: number | null;
  own_start: boolean;
  threshold: number | null;
  own_threshold: boolean;
  /** Null before the first answer, or without a start. */
  left: number | null;
  /** Null also for a currency that was never paid in, next to one that was. */
  level: 'ok' | 'low' | 'empty' | null;
  since: string | null;
  /** Requests whose cost is not known. */
  unpriced: number;
  /** Why the provider could not be asked. `left` is then an older answer. */
  error: string | null;
}

export interface QuotaChange {
  key: string;
  currency: string;
  watched: boolean;
  start: number | null;
  threshold: number | null;
  /** Counts from now on, for example after paying in. */
  restart: boolean;
}

export interface Candidate {
  path: string;
  added: boolean;
}

/** New versions of this program: tell me, install them by themselves, or do not look. */
export type Updates = 'ask' | 'auto' | 'never';

export interface NewVersion {
  version: string;
  /** Markdown */
  notes: string;
  page: string;
  published_at: string | null;
  archive: { package: string; name: string; url: string; signature_url: string; size: number } | null;
}

export type UpdateProgress =
  | { stage: 'downloading'; received: number; total: number }
  | { stage: 'waiting'; reasons: ('git' | 'answers' | 'tasks' | 'terminals' | 'page')[] }
  | { stage: 'restarting' };

export interface Update {
  /** Of the service that is running. */
  version: string;
  checked_at: string | null;
  found: NewVersion | null;
  /** The user knows of `found`. */
  told: boolean;
  /** How the last installation went. */
  result: { version: string; succeeded: boolean; seen: boolean } | null;
  /** Otherwise it has to be downloaded by hand. */
  can_install: boolean;
  progress: UpdateProgress | null;
  /** Why the last try ended before anything was replaced. */
  problem: { code: string; detail: string } | null;
}

export interface Autostart {
  /** Only an installed program can be started by the system. */
  available: boolean;
  on: boolean;
}

/** What a file is to Git: part of it, its history, named in `.gitignore`, or not known yet. */
export type StorageKind = 'tracked' | 'history' | 'ignored' | 'new';

export interface StorageEntry {
  name: string;
  folder: boolean;
  size: number;
  files: number;
  space: Record<StorageKind, number>;
}

export interface StorageLevel {
  path: string;
  size: number;
  files: number;
  /** Largest first. */
  entries: StorageEntry[];
  /** What is not in the list. */
  rest: number;
  rest_files: number;
}

export interface Storage {
  counted_at: string;
  size: number;
  files: number;
  space: Record<StorageKind, number>;
  disk: { size: number; free: number } | null;
  largest: { path: string; size: number; kind: StorageKind }[];
  /** Further folders of the same repository, not included in `size`. */
  worktrees: { path: string; size: number; ignored: number }[];
  /** This folder is such a further one. */
  history_elsewhere: boolean;
  skipped: number;
  top: StorageLevel;
}

export interface ProjectLogo {
  /** Best first. */
  candidates: string[];
  path: string | null;
  /** Several designs were found and nobody has chosen yet. */
  undecided: boolean;
  /** Most frequent file ending. */
  language: string | null;
}
