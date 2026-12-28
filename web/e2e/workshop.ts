import { mkdirSync, realpathSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { ago, agentsOf, begins, notice, placeOf, result, user, uses, write } from './atWork';
import { call, expect, open, openView, speak, type World } from './world';

/** Words that end a turn. */
export const says = (at: number, id: string, text: string) => {
  const answer = uses(at, id, '', {});
  return { ...answer, message: { ...answer.message, content: [{ type: 'text', text }], stop_reason: 'end_turn' } };
};

export const told = (text: string) => `From another session:\n\n${text}`;

export const QUESTION = 'The old notes have no date. Shall they stand at the top or at the end?';
const TASK = 'Let people share a note by a link that ends after a week. Try it with a note of ten pages.';
export const NEWS = 'The link works, and it ends after a week. Not tried: a note with pictures.';

export const steps = (done: number, ...names: string[]) => ({
  todos: names.map((content, at) => ({ content, status: at < done ? 'completed' : at === done ? 'in_progress' : 'pending' })),
});

/** Looks at files, every few minutes between two moments. */
export const reads = (from: number, to: number, id: string) =>
  Array.from({ length: Math.ceil((from - to) / 7) }, (_, at) => from - at * 7).flatMap((at) => [uses(at, `${id}${at}`, 'Read', { file_path: '/x' }), result(at, `${id}${at}`, 'ok')]);

export interface Talk {
  title: string;
  lines: object[];
  /** What the program says about it while it is open. */
  is?: 'busy' | 'idle';
  folder?: string;
}

/** Writes conversations of Claude Code that happened in a folder. */
export const teller = (world: World, cwd: string) => (id: string, { title, lines, is, folder = cwd }: Talk) => {
  const [first, ...rest] = lines;
  write(join(placeOf(world, folder), `${id}.jsonl`), [{ type: 'custom-title', customTitle: title }, { ...first, cwd: folder }, ...rest]);
  if (is) write(join(agentsOf(world), `sessions/${id}.json`), [{ sessionId: id, status: is }]);
};

/** One conversation starts another one. Its id is that of the act without `s-`. */
export const starts = (at: number, id: string, title: string, prompt: string) => [
  uses(at, id, 'mcp__ccd_session__start_session', { title, prompt }),
  result(at, id, `Started local_${id.slice(2)}.`),
];

/**
 * A team at work on a notepad: one that leads, conversations and helpers
 * around it, and one that has nothing to do with them.
 */
export function workshop(world: World) {
  const repo = world.repo('notepad');
  repo.write('src/notes.ts', 'export const notes = [];\n');
  repo.commit('feat: keep notes');
  repo.git('switch', '-q', '-c', 'feature/share');
  repo.write('src/share.ts', 'export const share = 1;\n');
  repo.commit('feat: share a note by a link');
  const commit = repo.git('rev-parse', '--short', 'HEAD').trim();
  repo.git('switch', '-q', 'main');
  repo.git('merge', '-q', '--no-ff', '-m', 'Merge the links', 'feature/share');

  const cwd = realpathSync(repo.path);
  // Whoever has nothing to do with the team is in nobody's way.
  const tree = join(realpathSync(world.folder), 'title');
  repo.git('worktree', 'add', '-q', '-b', 'fix/title', tree);
  const place = placeOf(world, cwd);
  const talk = teller(world, cwd);
  const works = {
    share: TASK,
    sort: 'Sort the notes by date, by name and by colour, and remember what was chosen last.',
    icons: 'Draw icons for the four places on the left, in one colour, and show them to the owner.',
    print: 'Print a note on A4 and A5, with the title on every page, and test both of them.',
    guide: 'Write the guide for the first start, in three languages, with a picture for each step.',
    import: 'Read the notes of the old version, and keep the ones that cannot be read in a folder.',
  };

  talk('lead', {
    title: '[WIP-PM] Notepad 2.0',
    is: 'idle',
    lines: [
      user(178, 'Bring the notepad to 2.0'),
      uses(177, 'l0', 'TodoWrite', steps(2, 'Links', 'Import', 'Sorting', 'Printing', 'Release')),
      result(177, 'l0', 'ok'),
      ...starts(174, 's-share', 'Share a note', works.share),
      ...starts(172, 's-import', 'Old notes', works.import),
      ...reads(168, 124, 'lr'),
      ...starts(120, 's-sort', 'Sort the notes', works.sort),
      ...starts(118, 's-icons', 'Icons for the places', works.icons),
      ...starts(116, 's-print', 'Print a note', works.print),
      ...starts(114, 's-guide', 'Guide for the first start', works.guide),
      ...reads(110, 64, 'ls'),
      uses(60, 'h-names', 'Agent', { description: 'Find what still has the old name', prompt: 'Look for every place that still says “Notes”.' }),
      { ...result(60, 'h-names', 'It runs.'), toolUseResult: { status: 'async_launched', agentId: 'names' } },
      uses(58, 'h-texts', 'Agent', { description: 'Compare the three languages', prompt: 'Name the texts that are missing in one of the languages.' }),
      { ...result(40, 'h-texts', 'None is missing.'), toolUseResult: { status: 'completed', agentId: 'texts' } },
      uses(39, 'm1', 'SendMessage', { to: 'local_share', message: 'Merged. Please try it, too:\n\n- with pictures\n- with a note that is longer than one page of paper' }),
      result(39, 'm1', 'ok'),
      says(38, 'l9', 'The links are in. Four others are on their way.'),
    ],
  });
  talk('share', {
    title: '[done-Dev] Share a note',
    lines: [
      user(173, told(works.share)),
      uses(172, 'a1', 'TodoWrite', steps(3, 'Make the link', 'Let it end', 'Test it')),
      result(172, 'a1', 'ok'),
      ...reads(170, 153, 'ar'),
      ...begins(150, 'a2', 'npm test', 'All tests'),
      says(149, 'a3', 'The tests run.'),
      notice(130, 'a2', 'completed'),
      uses(129, 'a4', 'Bash', { command: 'git commit -m x', description: 'Save it' }),
      result(129, 'a4', `[feature/share ${commit}] feat: share a note by a link`),
      uses(44, 'a5', 'SendMessage', { to: 'local_lead', message: NEWS }),
      result(44, 'a5', 'ok'),
      says(43, 'a6', NEWS),
    ],
  });
  talk('import', {
    title: '[Dev] Old notes',
    lines: [user(171, told(works.import)), uses(170, 'i1', 'Edit', { file_path: join(cwd, 'src/import.ts') }), result(150, 'i1', 'ok')],
  });
  talk('sort', {
    title: '[WIP-Dev] Sort the notes',
    is: 'busy',
    lines: [
      user(119, told(works.sort)),
      uses(118, 'b1', 'TodoWrite', steps(2, 'Sort by date', 'Sort by name', 'Sort by colour', 'Remember the choice')),
      result(118, 'b1', 'ok'),
      ...reads(116, 102, 'br'),
      ...begins(100, 'b2', 'npm run build', 'Build the page'),
      notice(96, 'b2', 'completed'),
      ...reads(95, 32, 'bs'),
      ...begins(30, 'b3', 'npm run lint', 'Look for mistakes in the style'),
      notice(28, 'b3', 'failed'),
      ...reads(27, 8, 'bt'),
      ...begins(6, 'b4', 'npm test', 'All tests'),
      uses(1, 'b5', 'Edit', { file_path: join(cwd, 'src/sort.ts') }),
      result(1, 'b5', 'ok'),
    ],
  });
  talk('icons', {
    title: '[WIP-Design] Icons for the places',
    is: 'idle',
    lines: [
      user(117, told(works.icons)),
      ...reads(116, 92, 'cr'),
      uses(90, 'c1', 'Edit', { file_path: join(cwd, 'src/icons.ts') }),
      result(90, 'c1', 'ok'),
      ...reads(88, 26, 'cs'),
      uses(24, 'c2', 'AskUserQuestion', {
        questions: [
          {
            question: QUESTION,
            header: 'Old notes',
            multiSelect: false,
            options: [
              { label: 'At the top', description: 'They are seen first' },
              { label: 'At the end', description: 'They are not in the way' },
            ],
          },
        ],
      }),
    ],
  });
  talk('print', {
    title: '[WIP-Dev] Print a note',
    is: 'idle',
    lines: [
      user(115, told(works.print)),
      uses(114, 'd1', 'TodoWrite', steps(2, 'A4', 'A5', 'Test both', 'The title on every page')),
      result(114, 'd1', 'ok'),
      ...reads(112, 34, 'dr'),
      ...begins(32, 'd2', 'npm test -- print', 'Test the printing'),
      says(31, 'd3', 'The tests run.'),
      notice(14, 'd2', 'failed'),
    ],
  });
  talk('guide', {
    title: '[WIP-Docs] Guide for the first start',
    // It was closed, so nobody can answer its question there any more.
    lines: [user(113, told(works.guide)), uses(110, 'e1', 'Edit', { file_path: join(cwd, 'docs/guide.md') }), result(110, 'e1', 'ok'), ...reads(108, 54, 'er'), says(52, 'e2', 'The guide is written.\nShall the pictures be dark or light?')],
  });
  talk('typo', {
    title: 'Repair a typing error',
    is: 'busy',
    lines: [{ ...user(16, 'Repair the typing error in the title'), gitBranch: 'fix/title' }, uses(7, 'f1', 'Edit', { file_path: join(tree, 'README.md') })],
    folder: tree,
  });

  const helper = (id: string, title: string, lines: object[]) => {
    const file = join(place, `lead/subagents/agent-${id}`);
    mkdirSync(join(place, 'lead/subagents'), { recursive: true });
    write(`${file}.jsonl`, lines.map((line) => ({ ...line, cwd, isSidechain: true })));
    write(`${file}.meta.json`, [{ agentType: 'Explore', description: title }]);
  };
  helper('names', 'Find what still has the old name', [user(60, 'Look for every place that still says “Notes”.'), ...reads(58, 5, 'gr'), uses(2, 'g1', 'Read', { file_path: '/x' }), result(1, 'g1', 'ok')]);
  helper('texts', 'Compare the three languages', [user(58, 'Name the texts that are missing in one of the languages.'), uses(50, 'g2', 'Read', { file_path: '/x' }), says(40, 'g3', 'None is missing.')]);
  return repo;
}

/** The board with its desks. */
export async function desks(page: Page, world: World, language: 'de' | 'en' | 'zh-CN' = 'en', view: 'flat' | 'solid' | null = 'flat') {
  const repo = workshop(world);
  await open(page, world, [repo]);
  await showDesks(page, language, view);
  return repo;
}

/**
 * The program can have a new address after a restart, where the page remembers
 * nothing. `null` is what somebody gets who has never chosen a view.
 */
export async function showDesks(page: Page, language: 'de' | 'en' | 'zh-CN', view: 'flat' | 'solid' | null = 'flat', leads = 'Notepad 2.0') {
  await expect(page.locator('main')).toBeVisible({ timeout: 20_000 });
  const { projects } = await call(page, 'GET', '/projects');
  await page.evaluate((project) => localStorage.setItem(`owo-board-part:${project}`, 'desks'), projects[0].id);
  if (view) await page.evaluate((one) => localStorage.setItem('owo-desks-view', one), view);
  await speak(page, language);
  await openView(page, language === 'zh-CN' ? '看板' : 'Board');
  // The 3D module loads only after the first desks arrive.
  await expect(desk(page, leads)).toBeVisible(view === 'solid' ? { timeout: 20_000 } : {});
}

/** The hook fixture can leave a low quota warning above the buttons in “For you”. */
export async function dismissQuota(page: Page) {
  const warning = page.locator('.on-top [role=status]').filter({ hasText: /only \d+% left/, visible: true });
  // The place of an upper one is kept as long as there is one below it.
  const close = warning.getByRole('button', { name: 'Dismiss message' }).last();
  while (await close.isVisible()) {
    const left = await warning.count();
    await close.click();
    await expect(warning).toHaveCount(left - 1);
  }
}

export const desk = (page: Page, name: string) => page.getByRole('article').filter({ has: page.getByRole('button', { name, exact: true }) });
export const needs = (page: Page) => page.getByRole('region', { name: 'For you' });
export const times = (page: Page) => page.getByRole('region', { name: 'Time', exact: true });
/** The time of the slider, so many minutes ago. */
export const back = (minutes: number) => Math.floor(Date.parse(ago(minutes)) / 1000);
