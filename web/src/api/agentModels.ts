// Models of agents. Part of `types.ts`, which mirrors the contract.

import type { Agent } from './types';

/** Both belong together. Without a value, the agent decides that part. */
export interface AgentModel {
  // An empty name is only on screen: somebody wants to type one, and has not yet.
  /** A short name such as `opus`, or a full one. */
  model: string | null;
  /** How hard it thinks, such as `high`. */
  effort: string | null;
}

/** Null leaves it to the next level: the project, the settings, the agent. */
export type AgentModels = Record<Agent, AgentModel | null>;

export interface AgentOffer {
  model: string;
  name: string;
  /** The full name behind a short one. */
  means: string | null;
  /** From little to much. Empty if there is nothing to choose. */
  efforts: string[];
  /** What it has without a choice. */
  effort: string | null;
}

export interface AgentOffers {
  agent: Agent;
  installed: boolean;
  models: AgentOffer[];
  /** What the agent takes without a choice. Null where nobody knows. */
  own: AgentModel;
  /** The level in the settings of the agent. It counts for every model that is chosen without one. */
  effort: string | null;
  /** Why there is no list. A name can be typed all the same. */
  error: string | null;
}

/** What pays once a subscription is used up. What is missing is not known. */
export interface Credits {
  unlimited: boolean;
  /** How many are left. They are not money. */
  left: string | null;
  /** In the smallest unit of `currency`. */
  spent: number | null;
  cap: number | null;
  currency: string | null;
}
