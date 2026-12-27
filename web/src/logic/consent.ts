import type { AiPolicy, Project } from '../api/types';

/** Asks whether a cloud may see the code of a project. */
export interface Consent {
  /** Two can follow each other, and the second one starts afresh. */
  id: number;
  project: Project;
  /** The provider, or the agent. */
  provider: string;
  /** An agent opens files by itself. Nothing is left out or masked there, so it has a permission of its own. */
  agent: boolean;
  answer: (policy: Exclude<AiPolicy, 'ask'> | null) => void;
}

/** The question in words, as keys. */
export const consentWords = ({ agent }: Consent) =>
  agent
    ? {
        title: 'consent.agent_title',
        text: 'consent.agent_text',
        lines: ['consent.agent_reads', 'consent.agent_beyond', 'consent.agent_only', 'consent.settings'],
      }
    : {
        title: 'consent.title',
        text: 'consent.text',
        lines: ['consent.sent', 'consent.withheld', 'consent.settings'],
      };
