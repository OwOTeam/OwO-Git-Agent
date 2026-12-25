/** Folders without Git, and their way to the first commit. */

export interface Outlook {
  path: string;
  /** Why the folder is better left alone. The code is one of `takeover_…`. */
  obstacle: { code: string; repositories: string[] } | null;
  /** Suggested name of the first branch. */
  branch: string;
}

/** What should rather be ignored than committed. */
export interface Suggestion {
  reason: 'dependencies' | 'output' | 'private' | 'large' | 'system';
  /** A folder ends with a slash. */
  name: string;
  rules: string[];
  files: number;
  size: number;
}

export interface Preparation {
  /** What is in the `.gitignore` at the top. */
  rules: string;
  suggestions: Suggestion[];
  files: number;
  size: number;
  /** Folders with a repository of their own. They are never taken in. */
  repositories: string[];
}
