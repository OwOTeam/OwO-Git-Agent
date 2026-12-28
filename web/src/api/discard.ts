/** Pass back the identifiers returned for this discard. */
export interface UndoDiscard {
  backup?: string | null;
  trash?: number | null;
  /** Omit to check for overlapping edits without restoring files. */
  apply?: boolean;
}

export interface DiscardRequest {
  tracked: string[];
  untracked: string[];
  with_undo?: boolean;
  undo?: UndoDiscard | null;
}

export interface Discarded {
  moved_to: string | null;
  submodules: string[];
}

export interface DiscardedWithUndo extends Discarded {
  backup: string | null;
  trash: number | null;
}

export interface UndoResult {
  /** Nothing is restored while any path is blocked. */
  blocked: string[];
}
