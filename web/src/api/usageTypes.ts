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

/** Who used something. `own` is this program itself, such as "Ask AI". */
export type Spender = Agent | 'own';

/** The four kinds of `tokens` do not overlap, and together they are the total. */
export interface TokenSum {
  requests: number;
  tokens: Tokens;
  /** Requests of which nobody said what they used. They are missing in `tokens`. */
  untold: number;
  /** What the same would have cost through the API. Mostly, nobody has paid that. */
  would: number;
  /** Requests that are missing in `would`. */
  unpriced: number;
}

/** One of the conversations that used most. */
export interface TalkTokens extends TokenSum {
  agent: Agent;
  talk: string;
  /** Null if it is not among the conversations of the project, mostly since its record is gone. */
  title: string | null;
  /** Otherwise it is in the trash, or not among them. */
  open: boolean;
  /** Handed out from here. The ledger counts it. */
  task: boolean;
  at: string;
}

/** Days with commits of the user before the first record. In none of the sums. */
export interface EarlierTokens {
  /** The day of the first record. */
  before: string;
  days: number;
  /** Null if there is too little to compare with: unknown, and not nothing. */
  guess: { tokens: number; average: number; compared: number } | null;
}

/** What a project has used from its beginning. All of it was found, so it is the least. */
export interface ProjectTokens extends Pick<TalkUsage, 'agents' | 'reading' | 'failed' | 'unread' | 'prices_checked'> {
  /** The day of the first request that was found. */
  since: string | null;
  total: TokenSum;
  /** The latest first. */
  months: (TokenSum & { month: string })[];
  /** Most tokens first, like the lists below. */
  models: (TokenSum & { by: Spender; model: string })[];
  spenders: (TokenSum & { by: Spender })[];
  talks: TalkTokens[];
  earlier: EarlierTokens | null;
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
