import type { MergeMethod } from './types';

/** Whether this account may do it anyway. With `pull_requests`, only by merging one. */
export type RuleException = 'never' | 'pull_requests' | 'always' | 'unknown';

type Plain =
  | 'no_force_push'
  | 'no_deletion'
  | 'no_creation'
  | 'no_update'
  | 'chosen_people'
  | 'locked'
  | 'no_merge_commits'
  | 'signatures'
  | 'conversations'
  | 'merge_queue'
  | 'quality'
  | 'coverage'
  | 'licenses'
  | 'copilot_review'
  /** Which tags they are for is not looked at. */
  | 'for_tags';

/** One thing that GitHub demands of a branch, or forbids. */
export type Demand =
  | { kind: Plain }
  | {
      kind: 'pull_request';
      approvals: number;
      code_owners: boolean;
      last_push: boolean;
      /** New commits make an approval void. */
      again: boolean;
      /** There are options without words here. */
      more: boolean;
    }
  /** What one pull request still lacks. `approvals`: how many more. Never in a ruleset. */
  | { kind: 'reviews'; changes: boolean; approvals: number; code_owners: boolean; last_push: boolean }
  | { kind: 'merge_ways'; ways: MergeMethod[] }
  | { kind: 'checks'; names: string[]; up_to_date: boolean; not_for_new: boolean }
  | { kind: 'deployments'; places: string[] }
  | { kind: 'workflows'; files: string[] }
  | { kind: 'scans'; tools: string[] }
  | {
      kind: 'pattern';
      of: 'message' | 'author' | 'committer' | 'branch';
      how: 'starts_with' | 'ends_with' | 'contains' | 'regex';
      text: string;
      not: boolean;
    }
  | { kind: 'paths' | 'extensions'; list: string[] }
  | { kind: 'path_length' | 'file_size'; most: number }
  /** Something this program does not know. */
  | { kind: 'unknown'; name: string };

export type BranchRule = Demand & { exception: RuleException };

/** `older` is the branch protection from before there were rulesets. */
export type RuleOrigin = 'repository' | 'organization' | 'enterprise' | 'older';

/** Rules that were set up together. */
export interface RuleSet {
  /** Its number on GitHub. The older protection has none. */
  id: number | null;
  origin: RuleOrigin;
  /** The organization or enterprise. Empty for the repository itself. */
  owner: string;
  name: string;
  page: string;
  rules: BranchRule[];
}

export interface RestingRuleSet {
  id: number;
  name: string;
  rest: 'off' | 'trial';
  origin: RuleOrigin;
  owner: string;
  page: string;
}

export interface BranchRules {
  branch: string;
  /** Rulesets that apply now. */
  sets: RuleSet[];
  older: {
    /** How much of it this account gets to know. */
    sight: 'none' | 'all' | 'part' | 'hidden';
    set: RuleSet | null;
  };
  resting: RestingRuleSet[];
  /** What the older protection demands although a ruleset demands it as well. */
  repeated: Demand[];
  /** Deleted here, and can be made again. */
  removed: KeptRules[];
  /** The account may change the rules of the repository. */
  manages: boolean;
  pages: { rulesets: string; older: string };
}

export interface ProtectedBranches {
  /** What the repository on GitHub is called here, such as `origin`. */
  remote: string;
  branches: string[];
  /** There are further ones. */
  more: boolean;
}

/** `maybe` depends on something that only GitHub knows. `excepted`: forbidden, but not for this account. */
export type Verdict = 'blocked' | 'maybe' | 'excepted';

/** A rule that stands in the way. */
export interface Obstacle {
  verdict: Verdict;
  rule: BranchRule;
  origin: RuleOrigin;
  owner: string;
  /** Name of the ruleset. */
  set: string;
  /** Empty if this account cannot open it. */
  page: string;
}

/** How much GitHub told. `nothing`: it did not answer in time, or not to this account. */
export type Told = 'all' | 'part' | 'nothing';

export interface RulesAhead {
  /** On GitHub. Empty if this is about tags. */
  branch: string;
  told: Told;
  /** The worst first. */
  obstacles: Obstacle[];
}

/** What a later push meets, depending on how something is brought in now. */
export interface RulesAfter {
  branch: string;
  told: Told;
  /** Also for a fast-forward. */
  merge: Obstacle[];
  rebase: Obstacle[];
}

/** The rules that can be changed here. */
export interface RuleWish {
  no_force_push: boolean;
  no_deletion: boolean;
  pull_request: boolean;
  approvals: number;
  conversations: boolean;
  checks: string[];
  signatures: boolean;
  no_merge_commits: boolean;
}

export interface KeptRules {
  key: string;
  name: string;
  at: string;
}

export interface RulesForm {
  /** Null for a new one. */
  set: number | null;
  name: string;
  wish: RuleWish;
  /** The administrators of the repository may do it anyway. */
  admins: boolean;
  /** Rules that stay as they are. */
  others: Demand[];
  more_exceptions: number;
  branches: string[];
  /** Taken by other rulesets. */
  names: string[];
  /** Checks that have run lately. Null if nobody knows. */
  checks: string[] | null;
}

export type RulesPlan =
  | { does: 'create'; name: string; wish: RuleWish; admins: boolean }
  | { does: 'change'; set: number; name: string; wish: RuleWish; admins: boolean }
  | { does: 'switch'; set: number; on: boolean }
  | { does: 'delete'; set: number }
  /** Puts back what was changed or deleted here. */
  | { does: 'restore'; kept: string };

/** What counts for the branch, from all rules together. */
export interface RuleStanding {
  wish: RuleWish;
  /** Administrators may do it anyway, as far as this ruleset is concerned. */
  admins: boolean;
  /** This ruleset counts at all. */
  on: boolean;
}

export type RuleWarning =
  /** Nobody can approve a pull request of their own. */
  | { kind: 'alone'; approvals: number }
  | { kind: 'unsigned' }
  | { kind: 'never_ran'; names: string[] }
  | { kind: 'private' };

export interface RulesPreview {
  seen: string;
  name: string;
  before: RuleStanding;
  after: RuleStanding;
  /** Patterns such as `refs/heads/main` or `~DEFAULT_BRANCH`. */
  branches: string[];
  except: string[];
  others: Demand[];
  more_exceptions: number;
  warnings: RuleWarning[];
  nothing: boolean;
}

export interface RulesDone {
  set: number | null;
  /** GitHub follows it for this branch. */
  works: boolean;
  /** GitHub keeps exactly what the preview has shown. */
  as_shown: boolean;
  kept: string | null;
}
