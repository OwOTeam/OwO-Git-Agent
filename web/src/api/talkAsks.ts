import type { Agent } from './boardTypes';
import type { Program } from './taskTypes';
import type { Tokens } from './usageTypes';
import type { Visitor } from './visits';

export type AskPayer = 'subscription' | 'metered' | 'unknown';

export interface TalkAsk {
  id: string;
  asker: Visitor & { agent: Program | null };
  agent: Agent;
  talk: string;
  title: string;
  question: string;
  answer: string | null;
  state: 'running' | 'done' | 'stopped' | 'failed';
  error: string | null;
  /** Estimated length of the target conversation before the question. */
  talk_tokens: number | null;
  tokens: Tokens | null;
  payer: AskPayer;
  /** Billionths of a dollar. */
  cost: number | null;
  started_at: string;
  ended_at: string | null;
}

export interface TalkAsks {
  asks: TalkAsk[];
  left_this_hour: number;
}
