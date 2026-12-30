// Questions to the model, and the accounts and servers behind them. Part of
// `types.ts`, which mirrors the contract.

import type { AnswerSource, FileDiff } from './types';
import type { McpOrigin } from './mcp';
import type { GitOperation, Rehearsal } from './taskTypes';

export type UseOutcome = 'running' | 'done' | 'failed' | 'refused';

/** Something the model looked up or did for an answer. */
export interface Used {
  tool: string;
  about: string;
  /** The MCP server it belongs to. Null for the own tools. */
  server: string | null;
  outcome: UseOutcome;
}

/** Kept separately from the tools so older conversations remain readable. */
export interface ToolReason {
  error: string;
  choices?: string[];
  detail?: string;
}

export interface ChatMessage {
  speaker: 'user' | 'assistant';
  text: string;
  /** Null for the user, and for answers of older versions. */
  source?: AnswerSource | null;
  used?: Used[];
  /** One slot per tool, or absent in older conversations. */
  reasons?: (ToolReason | null)[];
}

export type ChatQuestion =
  | { kind: 'tool'; server: string; tool: string; about: string }
  | { kind: 'git'; operation: GitOperation; command: string; rehearsal: Rehearsal | null };

export type Consent = 'no' | 'once' | 'always';

/** Usage reported for the last request of an answer, including cache and output. */
export interface ChatContext {
  provider: string;
  model: string;
  total: number;
  breakdown: { looked_up: number; conversation: number; base: number; other: number };
  messages: number;
  omitted: number;
}

export interface ChatContextLimit {
  limit: number | null;
  source: 'provider' | 'user' | 'unknown';
}

/** What a streamed answer reports besides its text. */
export type AssistEvent =
  | { type: 'model'; local: boolean }
  | { type: 'tool'; used: Used }
  | ({ type: 'tool_ended'; outcome: UseOutcome; about?: string } & Partial<ToolReason>)
  | { type: 'asks'; id: string; question: ChatQuestion }
  | { type: 'context'; context: ChatContext | null }
  | { type: 'changed' }
  | { type: 'thinking' };

export interface Rewritten {
  text: string;
  diff: FileDiff;
}

export type Reach = { kind: 'program'; line: string } | { kind: 'address'; url: string };

export interface ToolServer {
  id: string;
  name: string;
  reach: Reach;
  on: boolean;
  /** Tools that are used without asking. */
  allowed: string[];
  has_secret: boolean;
  /** The keyring does not say right now whether there is one. */
  secret_unread: boolean;
  /** It is being connected right now, which can take minutes. */
  starting: boolean;
  /** Only for a server from the directory. */
  origin: McpOrigin | null;
}

/** Only what is different: a window can be older than what is stored. */
export interface ServerChange {
  name?: string;
  reach?: Reach;
  on?: boolean;
  /** Tools to be asked about again. */
  forbid?: string[];
  secret?: string;
  /** Single variables or headers of a server from the directory. */
  fields?: Record<string, string>;
  /** Whether a project without cloud models may use it. */
  projects?: Record<string, boolean>;
}

export interface RemoteTool {
  name: string;
  about: string;
}

export interface ChatGpt {
  signed_in: boolean;
  /** Also of the account that was signed in last. */
  email: string | null;
  /** The user agreed that the plan is used. */
  plan: boolean;
  model: string;
  /** Waits for the user on this page. */
  url: string | null;
  error: string | null;
}
