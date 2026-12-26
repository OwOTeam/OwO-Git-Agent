/** Types for what requests to models used and cost. */

import type { Agent } from './boardTypes';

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
  /** How an agent is paid: with its subscription, credits beside it, or an API key. Null if that could not be told. */
  paid: 'plan' | 'key' | 'credits' | null;
  /** Milliseconds of all requests that were measured. Null if none was. */
  time: number | null;
  /** How many were. Earlier versions did not. */
  timed: number;
  /** Tokens for each second of writing. */
  speed: number | null;
}

/** Requests that ended with the same error. */
export interface UsageFailure {
  provider: string;
  model: string;
  /** Code of the error. */
  code: string;
  requests: number;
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
  /** Those that never reached the model are in none of the sums. */
  failures: UsageFailure[];
  prices_checked: string;
}

/** What a conversation was held with, as far as its record says so. */
export type TalkProgram = 'terminal' | 'desktop' | 'editor' | 'script' | 'unknown';

/**
 * What conversations outside of this program used. `cost` is what the same
 * would have cost through the API, so it never belongs to the money that was spent.
 */
export interface TalkUsage extends Pick<Usage, 'from' | 'to' | 'total' | 'days' | 'prices_checked'> {
  /** Whose conversations may be read. Nothing of others is in here. */
  agents: Agent[];
  /** Null once everything is read. `all` is 0 until the records are known. */
  reading: { done: number; all: number } | null;
  /** Of whom something could not be read or written down: their numbers are missing or wrong. */
  failed: Agent[];
  /** Records that could not be read, and so are not included. */
  unread: number;
  /** Most tokens first, like the lists below. */
  models: (UsageSum & { agent: Agent; model: string })[];
  /** The id is empty for folders outside of all projects. */
  projects: Usage['projects'];
  programs: (UsageSum & { agent: Agent; program: TalkProgram })[];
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
