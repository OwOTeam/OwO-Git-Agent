import { mkdirSync, realpathSync } from 'node:fs';
import { join } from 'node:path';
import { ago, agentsOf, begins, notice, placeOf, result, user, uses, write } from './atWork';
import { says, starts, steps, teller, told } from './workshop';
import type { World } from './world';

const HELP = 'Name every place in which a page of the invoice ends, and what stands at the end of it.';
const PART = 'Print the invoices on A4 and on A5, and try both with an invoice of three pages.';

/** One conversation for each way in which a turn can end, and what the page has to say about it. */
export const ROWS = [
  { id: 'done', title: 'Export the invoices', label: 'Done', colour: 'green' },
  { id: 'nolist', title: 'Name the files', label: 'Done', colour: 'green' },
  { id: 'marked', title: 'Clean the folders', label: 'Done', colour: 'green' },
  { id: 'asked', title: 'Choose the paper', label: 'Waiting for your answer', colour: 'orange', why: 'Asks you: A4 or A5?' },
  { id: 'asks', title: 'Print both sides', label: 'Waiting for your answer', colour: 'orange', why: 'Asks you: Shall I print on both sides?' },
  { id: 'left', title: 'Number the pages', label: 'Stopped with 3 steps left', colour: 'orange' },
  { id: 'wip', title: 'Draw the logo', label: 'Stopped, waits for you to go on', colour: 'orange' },
  { id: 'paused', title: 'Translate the letter', label: 'Stopped, waits for you to go on', colour: 'orange' },
  { id: 'stopped', title: 'Sort the drawers', label: 'Was stopped', colour: 'grey' },
  { id: 'limit', title: 'Check the sums', label: 'Failed', colour: 'red', why: 'The quota is used up' },
  { id: 'cut', title: 'Fold the paper', label: 'Not clear if it is done', colour: 'grey' },
  { id: 'closed', title: 'Order the ink', label: 'Waiting for your answer · Unconfirmed', colour: 'grey', why: 'Asked at the end: Black or blue?' },
  { id: 'old', title: 'Pack the boxes', label: 'Stopped with 2 steps left', colour: 'grey' },
  { id: 'permits', title: 'Empty the tray', label: 'Waits for your permission', colour: 'orange' },
  { id: 'runs', title: 'Test the printer', label: 'Working', colour: 'blue' },
  { id: 'lead', title: 'Printing 2.0', label: 'Working', colour: 'blue' },
  { id: 'part', title: 'Two sizes', label: 'Working', colour: 'blue' },
] as const;

/** All of them, with a time of their own each: the same request at the same time would be a copy. */
export function outcomes(world: World) {
  const repo = world.repo('printer');
  repo.write('src/print.ts', 'export const print = 1;\n');
  repo.commit('feat: print');
  const cwd = realpathSync(repo.path);
  const talk = teller(world, cwd);
  const list = (at: number, id: string, done: number, ...names: string[]) => [uses(at, id, 'TodoWrite', steps(done, ...names)), result(at, id, 'ok')];

  talk('done', { title: 'Export the invoices', is: 'idle', lines: [user(100, 'Export the invoices'), ...list(99, 'a1', 2, 'Read them', 'Write the file'), says(98, 'a2', 'The file is there.')] });
  talk('nolist', { title: 'Name the files', is: 'idle', lines: [user(105, 'Name the files'), says(104, 'b1', 'They have names now.')] });
  talk('marked', { title: '[done] Clean the folders', is: 'idle', lines: [user(110, 'Clean the folders'), ...list(109, 'c1', 1, 'Look', 'Clean'), says(108, 'c2', 'Enough for today.')] });
  talk('asked', { title: 'Choose the paper', is: 'idle', lines: [user(115, 'Choose the paper'), says(114, 'd1', 'Two sizes fit.\nA4 or A5?')] });
  const options = [{ label: 'Yes', description: 'It saves paper' }, { label: 'No', description: 'It is easier to read' }];
  const questions = [{ question: 'Shall I print on both sides?', header: 'Sides', multiSelect: false, options }];
  talk('asks', { title: 'Print both sides', is: 'idle', lines: [user(120, 'Save some paper'), uses(119, 'e1', 'AskUserQuestion', { questions })] });
  talk('left', { title: 'Number the pages', is: 'idle', lines: [user(125, 'Number the pages'), ...list(124, 'f1', 1, 'Count', 'Print the number', 'Try it', 'Write it down'), says(123, 'f2', 'They are counted.')] });
  talk('wip', { title: '[WIP] Draw the logo', is: 'idle', lines: [user(130, 'Draw the logo'), says(129, 'g1', 'The first one is drawn.')] });
  talk('paused', { title: '[paused-undone] Translate the letter', is: 'idle', lines: [user(135, 'Translate the letter'), says(134, 'h1', 'The first half is translated.')] });
  // Without an answer before, the next two would be in the trash.
  talk('stopped', { title: 'Sort the drawers', is: 'idle', lines: [user(142, 'Sort the drawers'), says(141, 'i1', 'Sorted by size.'), user(140, 'Now by colour'), user(139, '[Request interrupted by user]')] });
  const refused = { ...says(144, 'j2', 'No answer this time'), isApiErrorMessage: true, error: 'rate_limit' };
  refused.message = { ...refused.message, model: '<synthetic>' };
  talk('limit', { title: 'Check the sums', is: 'idle', lines: [user(147, 'Check the sums'), says(146, 'j1', 'The first ten are right.'), user(145, 'And the others?'), refused] });
  talk('cut', { title: 'Fold the paper', lines: [user(150, 'Fold the paper'), ...list(149, 'k1', 1, 'Look', 'Fold')] });
  talk('closed', { title: 'Order the ink', lines: [user(155, 'Order the ink'), says(154, 'l1', 'Black or blue?')] });
  const twoDays = 48 * 60;
  talk('old', { title: 'Pack the boxes', is: 'idle', lines: [user(twoDays, 'Pack the boxes'), ...list(twoDays - 1, 'm1', 1, 'Fold', 'Fill', 'Close'), says(twoDays - 2, 'm2', 'They are folded.')] });

  talk('permits', { title: 'Empty the tray', lines: [user(160, 'Empty the tray'), uses(3, 'n1', 'Bash', { command: 'rm tray', description: 'Empty it' })] });
  write(join(agentsOf(world), 'sessions/permits.json'), [{ sessionId: 'permits', status: 'waiting', waitingFor: 'permission prompt' }]);
  talk('runs', { title: 'Test the printer', is: 'idle', lines: [user(165, 'Test the printer'), ...begins(20, 'o1', 'npm test', 'All tests'), says(19, 'o2', 'The tests run.')] });

  // Whoever waits for somebody it sent out is at work as well.
  talk('lead', {
    title: 'Printing 2.0',
    is: 'idle',
    lines: [
      user(175, 'Bring the printing to 2.0'),
      ...starts(172, 's-part', 'Two sizes', PART),
      uses(171, 'p1', 'Agent', { description: 'Find the ends', prompt: HELP }),
      { ...result(168, 'p1', 'There are two.'), toolUseResult: { status: 'completed', agentId: 'ends' } },
      ...begins(167, 'p2', 'npm run lint', 'Look for mistakes'),
      notice(166, 'p2', 'completed'),
      says(163, 'p3', 'One is on its way.'),
    ],
  });
  talk('part', { title: 'Two sizes', is: 'busy', lines: [user(170, told(PART)), uses(1, 'q1', 'Edit', { file_path: join(cwd, 'src/print.ts') })] });
  const helpers = join(placeOf(world, cwd), 'lead/subagents');
  mkdirSync(helpers, { recursive: true });
  const aside = [user(171, HELP), uses(170, 'r1', 'Read', { file_path: '/x' }), says(169, 'r2', 'There are two. Shall I name more?')];
  write(join(helpers, 'agent-ends.jsonl'), aside.map((line) => ({ ...line, cwd, isSidechain: true })));
  write(join(helpers, 'agent-ends.meta.json'), [{ agentType: 'Explore', description: 'Find the ends' }]);
  return repo;
}

/** Since when the desks are asked, so that everybody has one. */
export const WEEK = () => ago(6 * 24 * 60);
