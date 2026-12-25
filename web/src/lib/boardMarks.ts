import type { Stage } from '../api/types';

/**
 * Marks to explain to the user, the same in every language. The program knows
 * more words, all of them in `crates/domain/src/board/title.rs`; a test makes
 * sure that these are among them.
 */
export const MARKS: { stage: Stage; marks: string[] }[] = [
  { stage: 'idea', marks: ['idea', 'maybe', 'someday'] },
  { stage: 'planned', marks: ['todo', 'next', 'paused', 'on-hold'] },
  { stage: 'doing', marks: ['WIP', 'testing', 'waiting', 'blocked'] },
  { stage: 'review', marks: ['review', 'need-review'] },
  { stage: 'done', marks: ['done', 'fixed', 'merged', 'shipped'] },
  { stage: 'archived', marks: ['archived', 'archive'] },
  { stage: 'dropped', marks: ['deprecated', 'cancelled', 'duplicate'] },
];
