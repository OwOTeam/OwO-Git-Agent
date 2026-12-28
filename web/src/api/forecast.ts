import type { RulesAhead } from './branchRules';
import type { Rehearsal, TidyStep, WikiPlace } from './types';

/** For a merge or rebase that waits for the user. */
export type OperationStep = 'continue' | 'skip' | 'abort';

/** Resolved files that differ from what a continuation would commit. */
export interface Pending {
  paths: string[];
  version: string;
}

export interface Decision {
  pending: Pending;
  /** Stage those files first, or commit only the staged versions. */
  stage: boolean;
}

interface Step {
  step: OperationStep;
  /** Only when continuing a merge. */
  message?: string | null;
  decision?: Decision | null;
}

export interface StepRequest extends Step {
  accepted?: string[];
}

/** What the user wants to do. See `Plan` of the service. */
export type Plan =
  | { does: 'pull' }
  | { does: 'push'; mode: 'normal' | 'force_with_lease' }
  | { does: 'switch'; name: string; remote: boolean }
  | { does: 'branch'; name: string; start: string | null }
  | { does: 'delete_branch' | 'delete_remote_branch' | 'prune' | 'sign_tag'; name: string }
  | { does: 'stash'; message: string }
  | { does: 'unstash'; index: number }
  | { does: 'restore'; backup: string }
  | ({ does: 'step' } & Step)
  | { does: 'pick' | 'revert'; commit: string }
  | { does: 'reset'; commit: string; mode: string }
  | { does: 'tidy'; head: string; steps: TidyStep[] }
  | { does: 'tag'; name: string; target: string | null; message: string }
  | { does: 'push_tags' | 'fetch_tags'; names: string[]; remote?: string }
  | { does: 'commit_wiki'; place: WikiPlace; message: string }
  | { does: 'commit_file'; path: string; message: string }
  | { does: 'sync_wiki' };

/** Where something is sent. */
export interface Target {
  remote: string;
  /** Never with a password. */
  url: string;
  /** Branches that get something new there. */
  branches: string[];
  github: boolean;
  /** Null if nobody knows. */
  public: boolean | null;
  /** For each branch on GitHub. Empty elsewhere. */
  rules: RulesAhead[];
}

export interface Forecast {
  /** The state it was made from. */
  seen: string;
  /** Everything is as it should be already. */
  nothing: boolean;
  /** Null if there is nothing to do, previews are off or a decision is still needed. */
  rehearsal: Rehearsal | null;
  pending?: Pending;
  /** Where something is sent. A remote can have several addresses. */
  to: Target[];
}

/** Sent along when something is carried out. The service refuses if there is another state by then. */
export const rehearsed = (seen: string) => ({ 'x-rehearsed': seen });
