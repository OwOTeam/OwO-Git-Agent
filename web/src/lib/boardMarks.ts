import type { Stage } from '../api/types';

/**
 * Marks to explain to the user. The program knows more words, all of them in
 * `crates/domain/src/board/title.rs`; a test makes sure that these are among them.
 */
export const MARKS: { stage: Stage; marks: [string, string][] }[] = [
  { stage: 'idea', marks: [['idea', '想法']] },
  {
    stage: 'planned',
    marks: [
      ['todo', '计划'],
      ['paused', '暂停'],
    ],
  },
  {
    stage: 'doing',
    marks: [
      ['WIP', '进行中'],
      ['waiting', '等待'],
    ],
  },
  { stage: 'done', marks: [['done', '完成']] },
  { stage: 'dropped', marks: [['deprecated', '废弃']] },
];
