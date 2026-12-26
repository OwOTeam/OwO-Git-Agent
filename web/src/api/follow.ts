import type { Agent } from './types';

/** The hook of this program in the settings of an agent (ADR-0060). */
export interface Hook {
  agent: Agent;
  /** `outdated` leads to a program that was moved, or part of it is missing. */
  state: 'off' | 'on' | 'outdated';
  /** The user has switched off all hooks of this agent. */
  silenced: boolean;
  /** The one file that is changed. */
  file: string;
}

/** With everything the user sees before it is switched on. The agents are asked for their versions. */
export interface AgentHook extends Hook {
  installed: boolean;
  version: string | null;
  /** The oldest version that can be followed. */
  oldest: string;
  /** What is added to it, word by word. */
  entries: string;
  /** Name of the error why it cannot be switched on. */
  obstacle: string | null;
}

export interface Hooks {
  agents: Hook[];
  /** Projects in which the user follows agents. */
  projects: { id: string; name: string }[];
}

/** Says only where something has happened, not what. */
export interface FollowNews {
  number: number;
  projects: string[];
}
