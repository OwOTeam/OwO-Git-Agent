/** Ignored files and the rules behind them. */

/** `copy` is only for this folder on this computer, `user` for all projects of the user. */
export type RulePlace = 'project' | 'copy' | 'user';

export interface RuleFile {
  place: RulePlace;
  /** Inside of the project for `project`, otherwise the whole path. */
  path: string;
  text: string;
}

export interface IgnoreRules {
  files: RuleFile[];
  /** Named by a rule, but Git keeps them because it already knew them. */
  without_effect: string[];
  more: boolean;
}

export interface Ignored {
  /** Folders end with a slash and stand for everything in them. */
  paths: string[];
  more: boolean;
}

export interface IgnoreReason {
  path: string;
  source: string;
  line: number;
  rule: string;
}

/** The first paths, and how many there are. */
export interface Affected {
  paths: string[];
  count: number;
}

export interface RuleTrial {
  /** Would be ignored from then on. */
  more: Affected;
  /** Would show up as new. */
  less: Affected;
}

export interface RuleChoice {
  place: RulePlace;
  path: string;
  /** What is in the file now. */
  text: string;
  /** `text` is the whole file with the rule. */
  rules: { scope: 'file' | 'ending' | 'folder'; rule: string; text: string }[];
}
