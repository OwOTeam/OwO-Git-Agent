import type { Chapter, Film } from '../lib/film';
import type { BoardPart } from './boardParts';
import type { Tab } from './project';

/*
 * The chapters of the guide that plays by itself. What is said is in the
 * translations, `film.<chapter>_<step>`, and what is shown in
 * `features/guide/film/scenes`. `point` is a place there, by its `data-at` or
 * its `data-key`.
 */

/** About 85 seconds. `film.test` keeps it below 90. */
export const BASIC = [
  {
    id: 'projects',
    captions: ['film.find_and_add'],
    steps: [[{ ms: 1200 }, { ms: 1000, point: 'search' }, { ms: 1300 }, { ms: 1000, point: 'add' }], [{ ms: 500 }, { ms: 3800 }]],
  },
  {
    id: 'commit',
    captions: [undefined, 'film.stage_and_commit'],
    steps: [
      [{ ms: 1100 }, { ms: 1000, point: 'row src/cart.ts' }, { ms: 2400 }],
      [
        { ms: 600 },
        { ms: 900, point: 'stage' },
        { ms: 600 },
        { ms: 800, point: 'agree' },
        { ms: 1500 },
        { ms: 900, point: 'commit' },
        { ms: 600 },
        { ms: 800, point: 'agree' },
        { ms: 1900 },
      ],
    ],
  },
  {
    id: 'branches',
    captions: [undefined, 'film.make_branch'],
    steps: [
      [{ ms: 1100 }, { ms: 900, point: 'dot a2' }, { ms: 2300 }],
      [{ ms: 800 }, { ms: 900, point: 'create' }, { ms: 600 }, { ms: 900, point: 'agree' }, { ms: 1300 }, { ms: 1000 }],
    ],
  },
  {
    id: 'sync',
    captions: [undefined, 'film.confirm_push'],
    steps: [
      [{ ms: 700 }, { ms: 900, point: 'pull' }, { ms: 1000 }, { ms: 1900 }, { ms: 900, point: 'go' }, { ms: 700 }],
      [{ ms: 300 }, { ms: 900, point: 'push' }, { ms: 900 }, { ms: 1600 }, { ms: 900, point: 'go' }, { ms: 1000 }],
    ],
  },
  {
    id: 'merge',
    steps: [[{ ms: 900, point: 'bring' }, { ms: 1300 }, { ms: 2700 }], [{ ms: 2600 }, { ms: 1000, point: 'choose' }, { ms: 2200 }]],
  },
  {
    id: 'conflicts',
    captions: ['film.choose_side', 'film.save_resolution'],
    steps: [
      [{ ms: 1700 }, { ms: 900, point: 'mine' }, { ms: 1500 }],
      [{ ms: 800, point: 'save' }, { ms: 600 }, { ms: 800, point: 'agree' }, { ms: 1500 }],
    ],
  },
  {
    id: 'undo',
    captions: ['film.review_backup'],
    steps: [[{ ms: 1500 }, { ms: 900, point: 'restore' }, { ms: 1400 }, { ms: 900, point: 'agree' }, { ms: 2300 }]],
  },
] as const satisfies Film;

/** For whoever wants to see more. Only what can be shown is in here. */
export const EXTRA = [
  {
    id: 'board',
    steps: [
      [{ ms: 1500 }, { ms: 2600 }, { ms: 2800 }],
      [{ ms: 700 }, { ms: 1000, point: 'card' }, { ms: 1000, point: 'done' }, { ms: 1500 }, { ms: 900, point: 'agree' }, { ms: 2200 }],
    ],
  },
  {
    id: 'desks',
    captions: ['film.watch_desks', 'film.find_waiting_desks'],
    steps: [[{ ms: 900 }, { ms: 1500 }, { ms: 3000 }], [{ ms: 700 }, { ms: 1700 }, { ms: 1100, point: 'answer' }, { ms: 2200 }]],
  },
  {
    id: 'ai',
    steps: [
      [{ ms: 1200 }, { ms: 1100, point: 'suggest' }, { ms: 900 }, { ms: 3200 }],
      [{ ms: 1900 }, { ms: 1100, point: 'gateway' }, { ms: 2600 }],
    ],
  },
  {
    id: 'tasks',
    captions: ['film.start_task', 'film.review_task'],
    steps: [
      [{ ms: 1700 }, { ms: 1100, point: 'begin' }, { ms: 1500 }, { ms: 2400 }],
      [{ ms: 2400 }, { ms: 1000, point: 'accept' }, { ms: 1300 }, { ms: 900, point: 'agree' }, { ms: 2000 }],
    ],
  },
] as const satisfies Film;

export type ChapterId = (typeof BASIC)[number]['id'] | (typeof EXTRA)[number]['id'];
export type Shown = Chapter & { id: ChapterId };

const ALL: readonly Shown[] = [...BASIC, ...EXTRA];
export const chaptersOf = (ids: readonly ChapterId[]): Shown[] => ALL.filter(({ id }) => ids.includes(id));

/**
 * The chapter that explains a view, or `null` if there is none yet. A new view
 * does not compile until it has its line here.
 */
export const EXPLAINED = {
  conflicts: 'conflicts',
  changes: 'commit',
  history: 'branches',
  branches: 'merge',
  board: { cards: 'board', tasks: 'tasks', talks: 'board', desks: 'desks' },
  // A file explains itself. The other two belong to the second round of chapters.
  file: null,
  wiki: null,
  github: null,
} satisfies Record<Exclude<Tab, 'board'>, ChapterId | null> & { board: Record<BoardPart, ChapterId> };
