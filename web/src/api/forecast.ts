import type { RulesAhead } from './branchRules';
import type { Rehearsal, TidyStep, WikiPlace } from './types';

/** For a merge or rebase that waits for the user. */
export type OperationStep = 'continue' | 'skip' | 'abort';

/** What the user wants to do. See `Plan` of the service. */
export type Plan =
  | { does: 'pull' }
  | { does: 'push'; mode: 'normal' | 'force_with_lease' }
  | { does: 'switch'; name: string; remote: boolean }
  | { does: 'branch'; name: string; start: string | null }
  | { does: 'delete_branch' | 'delete_remote_branch' | 'prune' | 'sign_tag'; name: string }
  | { does: 'stash'; message: string }
  | { does: 'unstash'; index: number }
  | { does: 'step'; step: OperationStep }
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
  /** Null if the user does not want to see it for this kind of operation. */
  rehearsal: Rehearsal | null;
  /** Where something is sent. A remote can have several addresses. */
  to: Target[];
}

/** Sent along when something is carried out. The service refuses if there is another state by then. */
export const rehearsed = (seen: string) => ({ 'x-rehearsed': seen });
