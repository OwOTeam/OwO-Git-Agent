/** What a project has on GitHub besides its commits. */

export interface Owner {
  login: string;
  organization: boolean;
}

export type MergeMethod = 'merge' | 'squash' | 'rebase';

export interface Repository {
  owner: string;
  name: string;
  url: string;
  description: string | null;
  private: boolean;
  /** Null for private repositories. */
  stars: number | null;
  forks: number | null;
  default_branch: string;
  can_write: boolean;
  has_issues: boolean;
  has_wiki: boolean;
  merge_methods: MergeMethod[];
}

export interface Published {
  url: string;
  pushed: boolean;
  error: string | null;
  detail: string;
}

export type RunState = 'waiting' | 'approval' | 'running' | 'passed' | 'failed' | 'cancelled' | 'skipped';

export interface Run {
  id: number;
  workflow: string;
  title: string;
  branch: string | null;
  event: string;
  state: RunState;
  number: number;
  attempt: number;
  commit: string;
  actor: string;
  started_at: string;
  updated_at: string;
  url: string;
}

export interface RunPage {
  runs: Run[];
  next_cursor: string | null;
}

export interface RunJob {
  id: number;
  name: string;
  state: RunState;
  started_at: string | null;
  completed_at: string | null;
  steps: { number: number; name: string; state: RunState }[];
  url: string;
}

export interface RunDetail {
  run: Run;
  jobs: RunJob[];
}

export interface LogLine {
  kind: 'text' | 'group' | 'command' | 'warning' | 'error';
  text: string;
}

export interface JobLog {
  lines: LogLine[];
  truncated: boolean;
}

export interface Workflow {
  id: number;
  name: string;
  path: string;
  active: boolean;
  by_hand: boolean;
}

export interface Release {
  id: number;
  tag: string;
  title: string;
  notes: string;
  draft: boolean;
  prerelease: boolean;
  author: string;
  created_at: string;
  published_at: string | null;
  url: string;
  assets: { name: string; size: number; downloads: number; url: string }[];
}

export interface ReleasePage {
  releases: Release[];
  next_cursor: string | null;
}

export type Review = 'approved' | 'changes_requested' | 'required' | 'commented';

export interface Comment {
  author: string;
  body: string;
  created_at: string;
  url: string;
  review: Review | null;
}

export interface Issue {
  number: number;
  title: string;
  state: 'open' | 'completed' | 'not_planned';
  author: string;
  created_at: string;
  updated_at: string;
  comments: number;
  labels: string[];
  url: string;
}

export interface IssuePage {
  issues: Issue[];
  total: number;
  next_cursor: string | null;
}

interface Talk {
  body: string;
  talk: Comment[];
  /** Comments that are only on GitHub. */
  earlier: number;
}

export type IssueDetail = Issue & Talk;

export interface Pull {
  number: number;
  title: string;
  state: 'open' | 'merged' | 'closed';
  draft: boolean;
  author: string;
  created_at: string;
  head: string;
  base: string;
  commit: string;
  from_fork: boolean;
  checks: RunState | null;
  review: Review | null;
  comments: number;
  url: string;
}

export interface PullPage {
  pulls: Pull[];
  total: number;
  next_cursor: string | null;
}

export interface Check {
  name: string;
  state: RunState;
  run: number | null;
  url: string | null;
}

export type MergeState = 'ready' | 'unstable' | 'conflicts' | 'behind' | 'blocked' | 'draft' | 'unknown';

export type PullDetail = Pull &
  Talk & {
    merge: MergeState;
    files: number;
    added: number;
    removed: number;
    check_list: Check[];
  };

export interface ReadmeLanguage {
  path: string;
  language: string;
}

/** A README on the default branch, with the languages beside GitHub's default README. */
export interface Readme {
  path: string;
  text: string;
  language: string | null;
  others: ReadmeLanguage[];
}
