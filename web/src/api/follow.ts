import type { DeskDoing } from './desks';
import type { Agent, GitOperation } from './types';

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
  /** The other hook, which holds commands of Git (ADR-0072). It goes into the same file. */
  hold: Pick<Hook, 'state'> & { entries: string };
}

export interface Hooks {
  agents: Hook[];
  /** Projects in which the user follows agents. */
  projects: { id: string; name: string }[];
  /** The hooks that hold commands of Git, and where the user wants that. */
  holds: Hook[];
  held: { id: string; name: string }[];
}

/** A line that ran without a question, because this program was closed or could not answer. */
export interface Missed {
  at: string;
  /** For saying up to where the user has seen them. */
  seconds: number;
  agent: Agent;
  /** Null if nobody knows where it ran. */
  project: string | null;
  project_name: string | null;
  operations: GitOperation[];
  /** The list was full then. This is no line, but stands for all that came after it. */
  full: boolean;
}

/** Says only where something has happened, not what. */
export interface FollowNews {
  number: number;
  projects: string[];
}

/** The first that fits counts: somebody waits for the user, somebody works, or nobody does because the quota is used up. */
export type Light = 'waits' | 'works' | 'limit';

export interface LitDesk {
  light: Light;
  /** Who waits longest, or has worked longest without a break. */
  agent: Agent;
  id: string;
  doing: DeskDoing;
  /** Without a break since then, whatever the steps were. Seconds since 1970. */
  since: number;
}

/** What goes on in one project. A quiet one has no lamp. */
export interface ProjectLamp extends LitDesk {
  project: string;
  /** Other active desks, even when their light differs from this one. */
  also?: LitDesk[];
  /** So many others have the same light. */
  others: number;
  /** When the quota is there again, if that is known. */
  back_at: number | null;
}
