import type { Stage } from '../api/types';

/**
 * Marks to explain to the user, the same in every language. The program knows
 * more words, all of them in `crates/domain/src/board/title.rs`; a test makes
 * sure that these are among them.
 */
export const MARKS: { stage: Stage; marks: string[] }[] = [
  { stage: 'idea', marks: ['idea', 'maybe', 'someday'] },
  { stage: 'planned', marks: ['todo', 'next', 'paused', 'on-hold'] },
  { stage: 'doing', marks: ['WIP', 'testing', 'review', 'waiting', 'blocked'] },
  { stage: 'done', marks: ['done', 'fixed', 'merged', 'shipped'] },
  { stage: 'dropped', marks: ['deprecated', 'cancelled', 'duplicate'] },
];
