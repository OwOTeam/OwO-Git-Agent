import { mkdirSync, realpathSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { codexTalk, talk } from './talks';
import { call, expect, open, openView, speak, test, type Repo, type World } from './world';

const ago = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString();
const day = (days: number) => ago(days * 24 * 60).slice(0, 10);
const COUNT = 'Count the places in which the customers are sorted, and name the file of each.';
const LOOK = 'Look for every place that sorts a list of customers, and write down what they have in common.';

const user = (at: number, content: unknown) => ({
  parentUuid: null,
  type: 'user',
  uuid: `u${at}`,
  timestamp: ago(at),
  gitBranch: 'main',
  message: { content },
});

/** An answer that uses a tool. It cost something. */
const uses = (at: number, id: string, name: string, input: object) => ({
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
const begins = (at: number, id: string, command: string, description?: string) => [
  uses(at, id, 'Bash', { command, description, run_in_background: true }),
  { ...result(at, id, 'It runs.'), toolUseResult: { backgroundTaskId: `task-${id}` } },
];

const notice = (at: number, id: string, status: string) => ({
  type: 'queue-operation',
  timestamp: ago(at),
  content: `<task-notification>\n<task-id>task-${id}</task-id>\n<status>${status}</status>\n</task-notification>`,
});

const result = (at: number, id: string, content: string) => user(at, [{ type: 'tool_result', tool_use_id: id, content }]);

function shop(world: World) {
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
  talk(world, repo, 'old', { title: 'First steps', request: 'Set the project up', reply: 'Done.', day: day(40) });
  codexTalk(world, repo, 'c', { request: 'Print the invoices', reply: 'Which size?', model: 'gpt-5-codex', day: day(1) });
  return repo;
}

/** A conversation that is at work, with a helper. */
function work(world: World, repo: Repo, commit: string) {
  const cwd = realpathSync(repo.path);
  const agents = join(world.folder, 'home/agents/claude');
  const place = join(agents, 'projects', cwd.replace(/[^a-zA-Z0-9]/g, '-'));
  const write = (file: string, lines: object[]) => {
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, lines.map((line) => `${JSON.stringify(line)}\n`).join(''));
  };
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

const parts = (page: Page) => page.getByRole('group', { name: 'What the board shows' });
const list = (page: Page, agent: string) => page.getByRole('region', { name: agent, exact: true });
const details = (page: Page, name: string) => page.getByRole('dialog', { name });

async function conversations(page: Page, world: World) {
  const repo = shop(world);
  await open(page, world, [repo]);
  await openView(page, 'Board');
  await parts(page).getByRole('button', { name: 'Conversations' }).click();
  await expect(list(page, 'Claude Code').getByRole('listitem')).toHaveCount(2);
  return repo;
}

test('the board shows who worked in the project, and what each one does', async ({ page, world }) => {
  await conversations(page, world);
  const claude = list(page, 'Claude Code').getByRole('listitem');
  // Whoever is at work comes first, and a helper stands with its conversation.
  await expect(claude.first()).toContainText('Sort the customers');
  await expect(claude.first()).toContainText('Working');
  await expect(claude.first()).toContainText('Now: Sort by the last order');
  await expect(claude.first()).toContainText('Opus 5.6 · 1/3 steps done · 1 file changed · 2 subagents · last active');
  await expect(claude.first()).toContainText('In the background: 2 running · 1 done · 1 failed');
  await expect(claude.last()).toContainText('Mail service');
  await expect(claude.last()).not.toContainText('Working');
  // A conversation of Codex is called after its first request.
  await expect(list(page, 'Codex').getByRole('listitem')).toContainText('Print the invoices');

  await page.getByRole('button', { name: 'Show 1 older one' }).click();
  await expect(claude).toHaveCount(3);
  await expect(page.getByRole('button', { name: /older one/ })).toHaveCount(0);

  // The choice stays, for this project.
  await page.reload();
  await openView(page, 'Board');
  await expect(list(page, 'Claude Code')).toBeVisible();
  await parts(page).getByRole('button', { name: 'Cards' }).click();
  await expect(page.getByRole('region', { name: 'Planned', exact: true })).toBeVisible();
});

test('one conversation says what came of it, and leads there', async ({ page, world }) => {
  await conversations(page, world);
  const name = page.getByRole('button', { name: 'Sort the customers' });
  const window = details(page, 'Sort the customers');
  await name.click();
  await expect(window).toContainText('Let the list of customers be sorted by name and by their last order');
  await expect(window.getByRole('heading', { name: 'Steps 1/3' })).toBeVisible();
  await expect(window.getByRole('img', { name: 'Done' })).toHaveCount(1);
  await expect(window.getByRole('img', { name: 'Open' })).toHaveCount(2);
  await expect(window.getByRole('heading', { name: 'Changed files 1' })).toBeVisible();
  await expect(window).toContainText('Files that were changed with a command cannot be seen here.');
  await expect(window).toContainText('5,000');
  await expect(window).toContainText('≈ $');
  // A file outside the project is not its business.
  await expect(window).not.toContainText('else.md');

  // The helper, and back to where it came from.
  await window.getByRole('button', { name: 'Look for lists' }).click();
  await details(page, 'Look for lists').getByRole('button', { name: 'A subagent of “Sort the customers”' }).click();

  await window.getByRole('button', { name: 'feat: sort customers by name' }).click();
  await expect(page.getByRole('heading', { name: 'feat: sort customers by name' })).toBeVisible();

  await openView(page, 'Board');
  await name.click();
  await window.getByRole('button', { name: 'src/sort.ts' }).click();
  await expect(page.getByText('export const sort = 1;')).toBeVisible();
});

test('commands in the background say what they are, how long they took and how they ended', async ({ page, world }) => {
  await conversations(page, world);
  await page.getByRole('button', { name: 'Sort the customers' }).click();
  const window = details(page, 'Sort the customers');
  await expect(window.getByRole('heading', { name: 'Commands in the background 3' })).toBeVisible();
  // Four of the six minutes were the same.
  const kinds = window.getByRole('list', { name: 'Time for each kind of command' });
  await expect(kinds).toContainText('Tests and checks 2 commands · 6 min (10 min one after the other) · includes waiting');
  await expect(kinds).toContainText('Running a service 1 command · 1 running');
  const commands = window.getByRole('list', { name: 'Commands in the background', exact: true }).locator('.chore');
  await expect(commands).toHaveCount(3);
  await expect(commands.first()).toContainText('Show the page while the list is made');
  await expect(commands.first()).toContainText('running');
  // Without words of the agent, its kind is its name.
  const lint = commands.filter({ hasText: '4 min' });
  await expect(lint).toContainText('Tests and checks');
  await expect(lint).toContainText('done');
  const test = commands.filter({ hasText: 'Test the list' });
  await expect(test).toContainText('failed');
  // The command itself is there on demand, without its secret.
  await expect(window.getByText('npm run lint')).toBeHidden();
  await test.getByText('Show the command').click();
  await expect(test.getByText('API_TOKEN=••• flock /tmp/a.lock npm test')).toBeVisible();
  await expect(window).not.toContainText('tomato');
});

test('subagents stand below the one that sent them, and can be read', async ({ page, world }) => {
  await conversations(page, world);
  await page.getByRole('button', { name: 'Sort the customers' }).click();
  const window = details(page, 'Sort the customers');
  await expect(window.getByRole('heading', { name: 'Started by it 1' })).toBeVisible();
  const first = window.getByRole('listitem').filter({ has: page.getByRole('button', { name: 'Look for lists' }) });
  await expect(first).toContainText('running');
  await first.getByRole('listitem').getByRole('button', { name: 'Count them' }).click();
  const second = details(page, 'Count them');
  await expect(second.getByRole('button', { name: 'A subagent of “Look for lists”' })).toBeVisible();
  await second.getByRole('button', { name: 'Read its conversation' }).click();
  const talk = page.getByRole('list', { name: 'Count them' });
  await expect(talk).toContainText('The conversation that started it');
  await expect(talk).toContainText(COUNT);
  await expect(page.getByRole('button', { name: 'Conversation…' })).toHaveCount(0);
});

test('a card says what still runs behind it', async ({ page, world }) => {
  await conversations(page, world);
  await parts(page).getByRole('button', { name: 'Cards' }).click();
  const card = page.getByRole('region', { name: 'In progress', exact: true }).getByRole('listitem').filter({ hasText: 'Sort the customers' });
  await expect(card).toContainText('2 running in the background');
});

test('Codex does not say what ran in the background, and that is written there', async ({ page, world }) => {
  await conversations(page, world);
  await page.getByRole('button', { name: 'Print the invoices' }).click();
  await expect(details(page, 'Print the invoices')).toContainText('do not say which commands ran in the background');
});

test('tiles say a little more, and the choice stays', async ({ page, world }) => {
  await conversations(page, world);
  await page.getByRole('group', { name: 'How they are shown' }).getByRole('button', { name: 'Tiles' }).click();
  const tile = list(page, 'Claude Code').getByRole('listitem').filter({ hasText: 'Sort the customers' });
  await expect(tile).toContainText('Let the list of customers be sorted by name and by their last order');
  await expect(tile).toContainText('Now: Sort by the last order');
  await page.reload();
  await openView(page, 'Board');
  await expect(tile.getByRole('button')).toBeVisible();
  await tile.getByRole('button').click();
  await expect(details(page, 'Sort the customers')).toBeVisible();
});

test('the map shows who sent out whom', async ({ page, world }) => {
  await conversations(page, world);
  await page.getByRole('group', { name: 'How they are shown' }).getByRole('button', { name: 'Map' }).click();
  const map = page.getByRole('region', { name: 'Map' });
  await expect(map).toContainText('shop');
  await expect(map.getByRole('button', { name: 'Print the invoices' })).toBeVisible();
  // Subagents are folded up, one level after the other.
  const first = map.getByRole('listitem').filter({ has: page.getByRole('button', { name: 'Sort the customers' }) }).last();
  await expect(map.getByRole('button', { name: 'Look for lists' })).toHaveCount(0);
  await first.getByRole('button', { name: '1 subagent' }).click();
  await expect(first.getByRole('button', { name: 'Look for lists' })).toBeVisible();
  await first.getByRole('button', { name: '1 subagent' }).click();
  await expect(first.getByRole('button', { name: 'Count them' })).toBeVisible();

  // Smaller, and moved with the mouse.
  await page.getByRole('button', { name: 'Zoom out' }).click();
  await expect(page.getByText('80%')).toBeVisible();
  await page.getByRole('button', { name: 'Zoom in' }).click();
  await page.setViewportSize({ width: 900, height: 700 });
  const box = (await map.boundingBox())!;
  await page.mouse.move(box.x + box.width - 12, box.y + 12);
  await page.mouse.down();
  await page.mouse.move(box.x + 60, box.y + 12, { steps: 5 });
  await page.mouse.up();
  expect(await map.evaluate((element) => element.scrollLeft)).toBeGreaterThan(50);
  await page.getByRole('button', { name: 'Fit the width' }).click();
  expect(await map.evaluate((element) => element.scrollLeft)).toBe(0);

  await map.getByRole('button', { name: 'Mail service' }).click();
  await expect(details(page, 'Mail service')).toBeVisible();
});

test('a conversation without usage says so, and does not say zero', async ({ page, world }) => {
  await conversations(page, world);
  await page.getByRole('button', { name: 'Mail service' }).click();
  const window = details(page, 'Mail service');
  await expect(window).toContainText('Unknown: the record does not say how much it used.');
  await expect(window).not.toContainText('$');
});

test('a card and its conversation lead to each other', async ({ page, world }) => {
  await conversations(page, world);
  await parts(page).getByRole('button', { name: 'Cards' }).click();
  await page.getByRole('region', { name: 'In progress', exact: true }).getByRole('button', { name: 'Sort the customers' }).click();
  const card = page.getByRole('dialog', { name: 'Card' });
  await card.getByRole('button', { name: 'See what it did' }).first().click();
  const window = details(page, 'Sort the customers');
  await expect(window.getByRole('heading', { name: 'Its cards 1' })).toBeVisible();
  await window.getByRole('listitem').filter({ hasText: 'In progress' }).getByRole('button').click();
  await expect(card).toBeVisible();
  await expect(window).toBeHidden();
});

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360 },
  { language: 'zh-CN', scheme: 'dark', width: 1360 },
  { language: 'de', scheme: 'light', width: 860 },
  { language: 'zh-CN', scheme: 'dark', width: 860 },
  { language: 'zh-CN', scheme: 'light', width: 320 },
  { language: 'de', scheme: 'dark', width: 320 },
] as const;

for (const { language, scheme, width } of LOOKS) {
  test(`conversations look right: ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const repo = shop(world);
    await open(page, world, [repo]);
    const { projects } = await call(page, 'GET', '/projects');
    const base = `/projects/${projects[0].id}/board`;
    const { cards } = await call(page, 'POST', `${base}/scan`, {});
    const { id } = cards.find(({ title }: { title: string }) => title === 'Sort the customers');
    await call(page, 'PUT', `${base}/cards/${id}/labels`, { labels: ['!customers', 'lists'], line: null });
    await page.evaluate((project) => localStorage.setItem(`owo-board-part:${project}`, 'talks'), projects[0].id);
    await speak(page, language);
    await page.setViewportSize({ width, height: 900 });
    await openView(page, language === 'zh-CN' ? '看板' : 'Board');
    await expect(page.locator('.actor')).toHaveCount(3);
    const name = `${ui}-conversations-${language}-${scheme}-${width}`;
    const ways = page.locator('.actors__ways');
    await ways.getByRole('button').nth(1).click();
    await expect(page.locator('.actor-tiles')).toHaveCount(2);
    await check(page, `${name}-tiles`);
    await ways.getByRole('button').nth(2).click();
    await page.locator('.talk-node__more').first().click();
    await check(page, `${name}-map`);
    await ways.getByRole('button').nth(0).click();
    await check(page, `${name}-1`);
    await page.locator('.actor__name').filter({ hasText: 'Sort the customers' }).click();
    await expect(page.locator('.actor-page')).toBeVisible();
    await check(page, `${name}-2`);
    await page.locator('.chores').scrollIntoViewIfNeeded();
    await page.locator('.chore summary').first().click();
    await check(page, `${name}-3`);
    await page.locator('.actor-things').last().scrollIntoViewIfNeeded();
    await check(page, `${name}-4`);
  });
}
