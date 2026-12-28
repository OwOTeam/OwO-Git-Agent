import { mkdirSync, realpathSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import type { Page } from '@playwright/test';
import { codexTalk, talk } from './talks';
import { expect, open, openView, type Repo, type World } from './world';

export const ago = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString();
const day = (days: number) => ago(days * 24 * 60).slice(0, 10);
export const COUNT = 'Count the places in which the customers are sorted, and name the file of each.';
const LOOK = 'Look for every place that sorts a list of customers, and write down what they have in common.';

export const user = (at: number, content: unknown) => ({
  parentUuid: null,
  type: 'user',
  uuid: `u${at}`,
  timestamp: ago(at),
  gitBranch: 'main',
  message: { content },
});

/** An answer that uses a tool. It cost something. */
export const uses = (at: number, id: string, name: string, input: object) => ({
  parentUuid: null,
  type: 'assistant',
  timestamp: ago(at),
  message: {
    id: `m-${id}`,
    model: 'claude-opus-5-6',
    content: [{ type: 'tool_use', id, name, input }],
    stop_reason: 'tool_use',
    usage: { input_tokens: 10, output_tokens: 1000, cache_read_input_tokens: 50_000, cache_creation_input_tokens: 2000 },
  },
});

/** A command that goes on by itself, from its call to the answer that it runs. */
export const begins = (at: number, id: string, command: string, description?: string) => [
  uses(at, id, 'Bash', { command, description, run_in_background: true }),
  { ...result(at, id, 'It runs.'), toolUseResult: { backgroundTaskId: `task-${id}` } },
];

export const notice = (at: number, id: string, status: string) => ({
  type: 'queue-operation',
  timestamp: ago(at),
  content: `<task-notification>\n<task-id>task-${id}</task-id>\n<status>${status}</status>\n</task-notification>`,
});

export const result = (at: number, id: string, content: string) => user(at, [{ type: 'tool_result', tool_use_id: id, content }]);

export function shop(world: World) {
  const repo = world.repo('shop');
  repo.write('TODO.md', '# To do\n\n- [ ] Paging\n');
  repo.commit('docs: list');
  repo.write('src/sort.ts', 'export const sort = 1;\n');
  repo.commit('feat: sort customers by name');
  const commit = repo.git('rev-parse', '--short', 'HEAD').trim();
  repo.write('README.md', '# Shop\n');
  repo.commit('docs: say what it is');
  work(world, repo, commit);
  talk(world, repo, 'b', { title: 'Mail service', request: 'Send mails through a queue', reply: 'Done.', model: 'claude-haiku-5-5', day: day(2) });
  talk(world, repo, 'old', { title: 'First steps', request: 'Set the project up', reply: 'It is set up.', day: day(40) });
  codexTalk(world, repo, 'c', { request: 'Print the invoices', reply: 'Which size?', model: 'gpt-5-codex', day: day(1) });
  return repo;
}

/**
 * Codex calls its commands from a script. From 0.162 on, it also writes down
 * each one that is over. The first one here went on in the background.
 */
export function scripts(world: World, repo: Repo, id: string, request: string, version: string, tells: boolean) {
  const event = (at: number, type: string, payload: object) => ({ timestamp: ago(at), type, payload });
  const runs = (from: number, to: number, id: string, command: string) => {
    const input = `const r = await tools.exec_command(${JSON.stringify({ cmd: command })});\ntext(r.output);\n`;
    const said = ['Script completed\nWall time 10.0 seconds\nOutput:\n', 'ok'].map((text) => ({ type: 'input_text', text }));
    return [
      event(from, 'response_item', { type: 'custom_tool_call', name: 'exec', call_id: id, input }),
      event(to, 'response_item', { type: 'custom_tool_call_output', call_id: id, output: said }),
    ];
  };
  const over = (from: number, to: number, id: string, command: string) => {
    const item = { type: 'CommandExecution', id, process_id: id, command: ['/bin/bash', '-lc', command], status: 'completed', exit_code: 0 };
    const [started_at_ms, completed_at_ms] = [from, to].map((at) => Date.parse(ago(at)));
    return event(to, 'event_msg', { type: 'item_completed', item, started_at_ms, completed_at_ms });
  };
  const cwd = realpathSync(repo.path);
  const asked = { type: 'message', role: 'user', content: [{ type: 'input_text', text: request }] };
  write(join(world.folder, 'home/agents/codex/sessions', ...ago(30).slice(0, 10).split('-'), `rollout-${id}.jsonl`), [
    event(30, 'session_meta', { id, cwd, cli_version: version, history_mode: 'paginated' }),
    event(30, 'response_item', asked),
    ...runs(29, 28.5, `${id}1`, 'npm run dev'),
    ...runs(28, 27, `${id}2`, 'npm test'),
    ...(tells ? [over(28, 27.01, `exec-${id}2`, 'npm test'), over(29, 25, `exec-${id}1`, 'npm run dev')] : []),
  ]);
}

export function write(file: string, lines: object[]) {
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, lines.map((line) => `${JSON.stringify(line)}\n`).join(''));
}

export const agentsOf = (world: World) => join(world.folder, 'home/agents/claude');
export const placeOf = (world: World, cwd: string) => join(agentsOf(world), 'projects', cwd.replace(/[^a-zA-Z0-9]/g, '-'));

/**
 * Two more that change the same file: one in the same folder at the same time,
 * and one that did it yesterday in a work tree of its own.
 */
export function rivals(world: World, repo: Repo) {
  const cwd = realpathSync(repo.path);
  const tree = join(realpathSync(world.folder), 'print');
  repo.git('worktree', 'add', '-q', '-b', 'print', tree);
  // The ids belong to one answer each. With the same ones, it would be a copy.
  const edits = (at: number, id: string, title: string, request: string, file: string) => [
    { type: 'custom-title', customTitle: title },
    { ...user(at, request), cwd },
    uses(at - 1, id, 'Edit', { file_path: file }),
    result(at - 1, id, 'ok'),
  ];
  write(join(placeOf(world, cwd), 'e.jsonl'), edits(8, 'e1', '[WIP] Group the customers', 'Show the customers in groups', join(cwd, 'src/sort.ts')));
  write(join(agentsOf(world), 'sessions/e.json'), [{ sessionId: 'e', status: 'busy' }]);
  write(join(placeOf(world, cwd), 'f.jsonl'), edits(24 * 60, 'f1', 'Print the list', 'Let me print the list', join(tree, 'src/sort.ts')));
}

/** Two more that changed all of these files, one after the other. */
export function crowd(world: World, repo: Repo, files: string[]) {
  const cwd = realpathSync(repo.path);
  for (const [id, title, hours] of [['g', 'Rename everything', 26], ['h', 'Tidy everything', 50]] as const) {
    const edits = files.flatMap((file, at) => [
      uses(hours * 60, `${id}${at}`, 'Edit', { file_path: join(cwd, file) }),
      result(hours * 60, `${id}${at}`, 'ok'),
    ]);
    write(join(placeOf(world, cwd), `${id}.jsonl`), [{ type: 'custom-title', customTitle: title }, { ...user(hours * 60, title), cwd }, ...edits]);
  }
}

/** A conversation that is at work, with a helper. */
function work(world: World, repo: Repo, commit: string) {
  const cwd = realpathSync(repo.path);
  const agents = agentsOf(world);
  const place = placeOf(world, cwd);
  const todos = [
    { content: 'Sort by name', status: 'completed' },
    { content: 'Sort by the last order', status: 'in_progress' },
    { content: 'Remember the choice', status: 'pending' },
  ];
  write(join(place, 'a.jsonl'), [
    { type: 'custom-title', customTitle: '[WIP] Sort the customers' },
    { ...user(20, 'Let the list of customers be sorted by name and by their last order'), cwd },
    uses(19, 't1', 'TodoWrite', { todos }),
    result(19, 't1', 'ok'),
    uses(18, 't2', 'Edit', { file_path: join(cwd, 'src/sort.ts') }),
    result(18, 't2', 'ok'),
    uses(17, 't3', 'Write', { file_path: '/somewhere/else.md' }),
    result(17, 't3', 'ok'),
    uses(16, 't4', 'Bash', { command: 'git commit -m x', description: 'Save it' }),
    result(16, 't4', `[main ${commit}] feat: sort customers by name`),
    ...begins(16, 'b1', 'API_TOKEN=tomato-soup flock /tmp/a.lock npm test', 'Test the list'),
    ...begins(16, 'b2', 'npm run lint'),
    uses(15, 't5', 'Agent', { description: 'Look for lists', prompt: LOOK }),
    notice(12, 'b2', 'completed'),
    notice(10, 'b1', 'failed'),
    ...begins(9, 'b3', 'npm run dev', 'Show the page while the list is made'),
  ]);
  write(join(agents, 'sessions/a.json'), [{ sessionId: 'a', status: 'busy' }]);
  const helper = join(place, 'a/subagents/agent-h7');
  write(`${helper}.jsonl`, [
    { ...user(15, LOOK), cwd, isSidechain: true },
    { ...uses(14, 'h1', 'Agent', { description: 'Count them', prompt: COUNT }), isSidechain: true },
    { ...result(13, 'h1', 'Three'), isSidechain: true, toolUseResult: { status: 'completed', agentId: 'h8' } },
  ]);
  write(join(place, 'a/subagents/agent-h8.jsonl'), [
    { ...user(14, COUNT), cwd, isSidechain: true },
    { ...uses(13, 'h2', 'Read', { file_path: '/x' }), isSidechain: true },
  ]);
  write(join(place, 'a/subagents/agent-h8.meta.json'), [{ agentType: 'Explore', description: 'Count them' }]);
  write(`${helper}.meta.json`, [{ agentType: 'Explore', description: 'Look for lists' }]);
}

export const parts = (page: Page) => page.getByRole('group', { name: 'What the board shows' });
/** The combined list, or the agent's own section in the grouped list and tiles. */
export const list = (page: Page, agent: string) =>
  page.getByRole('region', { name: agent, exact: true }).or(
    page.getByRole('region', { name: 'List', exact: true }).filter({ has: page.getByText(agent, { exact: true }) }),
  );
export const details = (page: Page, name: string) => page.getByRole('dialog', { name });

export async function conversations(page: Page, world: World, more?: (repo: Repo) => void) {
  const repo = shop(world);
  more?.(repo);
  await open(page, world, [repo]);
  await openView(page, 'Board');
  await parts(page).getByRole('button', { name: 'Conversations' }).click();
  await expect(list(page, 'Claude Code').getByRole('button', { name: 'Sort the customers', exact: true })).toBeVisible();
  return repo;
}

/** Every language, both schemes and three widths, without trying all of them together. */
export const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360 },
  { language: 'zh-CN', scheme: 'dark', width: 1360 },
  { language: 'de', scheme: 'light', width: 860 },
  { language: 'zh-CN', scheme: 'dark', width: 860 },
  { language: 'zh-CN', scheme: 'light', width: 320 },
  { language: 'de', scheme: 'dark', width: 320 },
] as const;
