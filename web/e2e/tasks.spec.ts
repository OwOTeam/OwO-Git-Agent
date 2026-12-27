import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check, colourOf } from './checks';
import { call, expect, open, openView, speak, test as base, type World } from './world';

const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');

const test = base.extend({
  world: async ({ world }, use) => {
    world.env.OWO_GIT_AGENT_CLAUDE = join(AGENTS, 'claude');
    world.env.OWO_GIT_AGENT_CODEX = join(AGENTS, 'codex');
    await use(world);
  },
});

async function start(page: Page, world: World, allowed = true) {
  const repo = world.repo('shop');
  repo.write('greeting.ts', "export const greeting = 'Hi';\n");
  repo.commit('feat: start');
  repo.write('notes.txt', 'mine\n');
  await open(page, world, [repo]);
  if (allowed) {
    const { projects } = await call(page, 'GET', '/projects');
    await call(page, 'PUT', `/projects/${projects[0].id}`, { ...projects[0], agent_policy: 'allow' });
    await page.reload();
  }
  await openView(page, 'Tasks');
  return repo;
}

async function begin(page: Page, text: string, agent: string, permission: string) {
  await page.getByRole('textbox', { name: 'What should be done?' }).fill(text);
  await page.getByRole('group', { name: 'Agent' }).getByRole('button', { name: agent }).click();
  await page.getByRole('group', { name: 'Permissions' }).getByRole('button', { name: permission }).click();
  await page.getByRole('button', { name: 'Start', exact: true }).click();
}

test('Claude Code asks, is allowed, takes a remark and is accepted', async ({ page, world, ui }) => {
  const repo = await start(page, world);
  await check(page, `${ui}-task-new`);
  await begin(page, 'Please greet people\nin a friendly way', 'Claude Code', 'Ask me');
  await expect(page.getByRole('heading', { name: 'Please greet people' })).toBeVisible();
  // It has used a tool of this program to find out where it is.
  await expect(page.getByText('I am on main.')).toBeVisible();
  const request = page.getByRole('alert').filter({ hasText: 'Claude Code asks for permission' });
  await expect(request).toContainText('greeting.ts');
  // In the list, where this task is chosen, and above its course.
  for (const label of await page.getByText('Needs an answer', { exact: true }).all()) expect(await colourOf(label)).toBe('orange');
  await check(page, `${ui}-task-asks`);
  await request.getByRole('button', { name: 'Allow' }).click();

  await expect(page.getByText('The greeting is there.')).toBeVisible();
  await expect(page.getByText('1 changed file')).toBeVisible();
  // Only what the agent did, not what was there before.
  await expect(page.getByRole('list', { name: '1 changed file' })).not.toContainText('notes.txt');
  await expect(page.getByRole('region', { name: 'Changes in greeting.ts' })).toContainText('Hello');
  // What a model wrote is marked: the result with a ground, the rest with a sign.
  await expect(page.locator('.claim')).toContainText('The greeting is there.');
  await expect(page.getByText('I am on main.').locator('xpath=ancestor::div[contains(@class, "task__said")]').getByRole('img', { name: 'AI, please check' })).toBeVisible();
  await check(page, `${ui}-task-ready`);

  await page.getByRole('button', { name: 'Remark on line 1' }).click();
  await page.getByRole('dialog').getByRole('textbox').fill('Say good morning');
  await page.getByRole('dialog').getByRole('button', { name: 'Add' }).click();
  const say = page.getByRole('textbox', { name: 'What should be different?' });
  await expect(say).toHaveValue('greeting.ts:1 Say good morning');
  // The files stay on screen while they are looked at again.
  await page.route('**/changes', async (route) => {
    await new Promise((done) => setTimeout(done, 2500));
    // It may have been let through meanwhile, because this ends below.
    await route.continue().catch(() => undefined);
  });
  await page.getByRole('button', { name: 'Send' }).click();
  await expect(page.getByRole('alert').getByRole('button', { name: 'Allow' })).toBeVisible();
  await expect(page.getByRole('list', { name: '1 changed file' })).toBeVisible({ timeout: 500 });
  await page.unroute('**/changes');
  await page.getByRole('alert').getByRole('button', { name: 'Allow' }).click();
  await expect(page.getByRole('region', { name: 'Changes in greeting.ts' })).toContainText('good morning');
  await page.getByRole('button', { name: 'Accept' }).click();
  await expect(page.getByText('Accepted. The changes are waiting to be committed.')).toBeVisible();
  expect(repo.read('greeting.ts')).toContain('good morning');
  expect(repo.git('for-each-ref', 'refs/owo-task')).toBe('');
});

test('Codex is refused, stopped, and everything is taken back', async ({ page, world }) => {
  const repo = await start(page, world);
  await begin(page, 'write a file', 'Codex', 'Ask me');
  await page.getByRole('alert').getByRole('button', { name: 'Refuse' }).click();
  await expect(page.getByText('refused', { exact: true }).last()).toBeVisible();
  await expect(page.getByText('No files were changed.')).toBeVisible();

  await page.getByRole('textbox', { name: 'What should be different?' }).fill('wait for it');
  await page.getByRole('button', { name: 'Send' }).click();
  repo.write('greeting.ts', 'broken\n');
  await page.getByRole('button', { name: 'Stop', exact: true }).click();
  await expect(page.getByText('Stopped').first()).toBeVisible();
  await expect(page.getByText('1 changed file')).toBeVisible();
  await page.getByRole('button', { name: 'Take back' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Take back' }).click();
  await expect(page.getByText('Everything is as before the task')).toBeVisible();
  expect(repo.read('greeting.ts')).toContain('Hi');
  expect(repo.read('notes.txt')).toBe('mine\n');
  await page.getByRole('button', { name: 'Remove from list' }).click();
  await expect(page.getByText('No tasks yet')).toBeVisible();
});

test('a check without a command is not left out in silence', async ({ page, world }) => {
  await start(page, world);
  await page.getByRole('textbox', { name: 'What should be done?' }).fill('Please greet people');
  const begins = page.getByRole('button', { name: 'Start', exact: true });
  await expect(begins).toBeEnabled();
  await page.getByRole('checkbox', { name: 'Run a check' }).check();
  await expect(begins).toBeDisabled();
  await expect(page.getByText('The check needs a command')).toBeVisible();
  await page.getByRole('textbox', { name: /^Command/ }).fill('true');
  await expect(begins).toBeEnabled();
});

test('works in a worktree, asks for consent first, and leaves a branch', async ({ page, world }) => {
  const repo = await start(page, world, false);
  await page.getByRole('checkbox', { name: 'Work in a separate folder' }).check();
  await begin(page, 'make something', 'Codex', 'Automatic');
  // Nobody has decided yet whether an agent may read the files.
  await page.getByRole('dialog').getByRole('button', { name: 'Allow for this project' }).click();
  await expect(page.getByText('Ready to review').first()).toBeVisible();
  expect(repo.git('status', '--porcelain')).toBe('?? notes.txt');
  await page.getByRole('button', { name: 'Accept' }).click();
  await page.getByRole('dialog').getByRole('textbox').fill('feat: make something');
  await page.getByRole('dialog').getByRole('button', { name: 'Accept' }).click();
  await expect(page.getByText(/The result is on task\/make-something-/)).toBeVisible();
  const branch = repo.git('branch', '--list', 'task/*').trim();
  expect(repo.git('log', '-1', '--format=%s', branch)).toBe('feat: make something');
  expect(repo.git('worktree', 'list').split('\n')).toHaveLength(1);
});

test('agents are asked about separately, in words that are true for them', async ({ page, world, ui }) => {
  await start(page, world, false);
  const { projects } = await call(page, 'GET', '/projects');
  // Somebody who has said yes to "Ask AI" before there was a second question.
  await call(page, 'PUT', `/projects/${projects[0].id}`, { ...projects[0], ai_policy: 'allow' });
  await page.reload();
  await openView(page, 'Tasks');
  await expect(page.getByText('Codex opens files by itself, .env and keys included.')).toBeVisible();
  await page.getByRole('checkbox', { name: 'Run a check' }).check();
  await page.getByRole('textbox', { name: /^Command/ }).fill('true');
  await begin(page, 'make something', 'Codex', 'Automatic');
  const asked = page.getByRole('dialog');
  await expect(asked.getByRole('heading', { name: 'May agents read the files of shop?' })).toBeVisible();
  await expect(asked).toContainText('It opens files by itself, .env and key files included. Nothing is masked.');
  await expect(asked).not.toContainText('left out, and known kinds of tokens');
  await check(page, `${ui}-agent-consent`);
  await asked.getByRole('button', { name: 'Cancel' }).click();
  // A "no" costs nothing of what was written.
  await expect(page.getByRole('textbox', { name: 'What should be done?' })).toHaveValue('make something');
  await page.getByRole('button', { name: 'Start', exact: true }).click();
  await asked.getByRole('button', { name: 'Allow for this project' }).click();
  await expect(page.getByText('Ready to review').first()).toBeVisible();
  // Saving the check for the project does not take the answer back.
  const now = (await call(page, 'GET', '/projects')).projects[0];
  expect(now).toMatchObject({ ai_policy: 'allow', agent_policy: 'allow', check: { command: 'true' } });
});

test('an agent that asks for nothing is chosen anew for every task', async ({ page, world }) => {
  await start(page, world);
  const { projects } = await call(page, 'GET', '/projects');
  // As it was saved when this was still remembered.
  await page.evaluate((id) => localStorage.setItem(`owo-task-${id}`, JSON.stringify({ permission: 'full', tree: true })), projects[0].id);
  await page.reload();
  await openView(page, 'Tasks');
  const permission = (name: string) => page.getByRole('group', { name: 'Permissions' }).getByRole('button', { name });
  await expect(permission('Automatic')).toHaveAttribute('aria-pressed', 'true');
  // The other choices are still there.
  await expect(page.getByRole('checkbox', { name: 'Work in a separate folder' })).toBeChecked();
  await page.getByRole('checkbox', { name: 'May push' }).check();
  await begin(page, 'make something', 'Codex', 'Everything');
  await expect(page.getByText('Ready to review').first()).toBeVisible();
  await page.getByRole('button', { name: 'New task' }).click();
  await expect(permission('Everything')).toHaveAttribute('aria-pressed', 'false');
  await expect(permission('Automatic')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByRole('checkbox', { name: 'May push' })).not.toBeChecked();
  await permission('Everything').click();
  await expect(page.getByText(/can change anything on this computer/)).toBeVisible();
});

test('a new task has a part for each question, and uses the room', async ({ page, world, ui }) => {
  await start(page, world);
  for (const [language, tab, theme, width, columns] of [
    ['en', 'Tasks', 'light', 1920, 2],
    ['zh-CN', '任务', 'light', 1920, 2],
    ['zh-CN', '任务', 'dark', 1920, 2],
    ['de', 'Aufgaben', 'light', 1920, 2],
    ['de', 'Aufgaben', 'dark', 1360, 1],
    ['zh-CN', '任务', 'light', 860, 1],
  ] as const) {
    await page.setViewportSize({ width, height: 1000 });
    await page.emulateMedia({ colorScheme: theme });
    await speak(page, language);
    await openView(page, tab);
    const parts = page.locator('.new-task__parts > div');
    await expect(parts).toHaveCount(2);
    const [first, second] = [await parts.first().boundingBox(), await parts.last().boundingBox()];
    expect(second!.y === first!.y ? 2 : 1).toBe(columns);
    await expect(page.locator('.new-task__parts h2')).toHaveCount(4);
    await page.locator('.new-task').getByRole('checkbox').last().check();
    await check(page, `${ui}-task-parts-${language}-${width}-${theme}`);
  }
});

test('both permissions can be changed in the settings of the project', async ({ page, world, ui }) => {
  await start(page, world);
  await page.getByRole('button', { name: /^shop/ }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Project settings' }).click();
  const agents = page.getByLabel('Agents and the files of this project');
  await expect(agents).toHaveValue('allow');
  await agents.selectOption('ask');
  await check(page, `${ui}-project-permissions`);
  await page.getByLabel('AI and the code of this project').selectOption('local_only');
  // Agents are never local.
  await expect(agents).toBeDisabled();
  await page.getByRole('button', { name: 'Save' }).click();
  const saved = async () => (await call(page, 'GET', '/projects')).projects[0];
  await expect.poll(saved).toMatchObject({ ai_policy: 'local_only', agent_policy: 'ask' });
});

test('a permission that another window took back stays taken back', async ({ page, world }) => {
  await start(page, world);
  // This window goes on with what it has read before.
  const old = await call(page, 'GET', '/projects');
  await page.route('**/api/v1/projects', async (route) => {
    const later = route.request().method() !== 'GET' || (await page.getByRole('menu').count()) === 0;
    return later ? route.continue() : route.fulfill({ json: old });
  });
  const project = async () => (await call(page, 'GET', '/projects')).projects[0];
  const row = page.getByRole('button', { name: /^shop/ }).first();
  const takeBack = async () => call(page, 'PUT', `/projects/${old.projects[0].id}`, { ...(await project()), agent_policy: 'ask' });
  const giveAgain = async () => call(page, 'PUT', `/projects/${old.projects[0].id}`, { ...(await project()), agent_policy: 'allow' });

  await row.click({ button: 'right' });
  await takeBack();
  await page.getByRole('menuitem', { name: 'Pin to the top' }).click();
  await expect.poll(async () => (await project()).pinned).toBe(true);
  expect((await project()).agent_policy).toBe('ask');

  await giveAgain();
  await page.reload();
  await row.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Project settings' }).click();
  await expect(page.getByLabel('Agents and the files of this project')).toHaveValue('allow');
  await takeBack();
  await page.getByLabel('Name', { exact: true }).fill('store');
  await page.getByRole('button', { name: 'Save' }).click();
  await expect.poll(async () => (await project()).name).toBe('store');
  expect((await project()).agent_policy).toBe('ask');

  // The same for what is allowed in all projects.
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), read_claude: true });
  await page.reload();
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await expect(page.getByLabel('Show pictures from the internet')).toBeVisible();
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), read_claude: false });
  await page.getByLabel('Show pictures from the internet').click();
  await expect.poll(async () => (await call(page, 'GET', '/settings')).online_pictures).toBe(true);
  expect((await call(page, 'GET', '/settings')).read_claude).toBe(false);
});

test('a result with a password in it is shown before it becomes a branch', async ({ page, world }) => {
  const repo = await start(page, world);
  await page.getByRole('checkbox', { name: 'Work in a separate folder' }).check();
  await begin(page, 'make something', 'Codex', 'Automatic');
  await expect(page.getByText('Ready to review').first()).toBeVisible();
  const { projects } = await call(page, 'GET', '/projects');
  const tasks = `/projects/${projects[0].id}/tasks`;
  const { tree } = await call(page, 'GET', `${tasks}/${(await call(page, 'GET', tasks))[0].id}`);
  writeFileSync(join(tree.folder, 'config.yaml'), 'password: hunter2\n');
  await page.getByRole('button', { name: 'Accept' }).click();
  const found = page.getByRole('dialog');
  await expect(found.getByRole('heading', { name: 'config.yaml' })).toBeVisible();
  await found.getByRole('button', { name: 'Cancel' }).click();
  // Backups have commits too, but they are not branches.
  expect(repo.git('log', '--branches', '--oneline').split('\n')).toHaveLength(1);
  await page.getByRole('button', { name: 'Accept' }).click();
  await found.getByRole('checkbox').check();
  await found.getByRole('button', { name: 'Commit' }).click();
  await page.getByRole('dialog').getByRole('textbox').fill('feat: make something');
  await page.getByRole('dialog').getByRole('button', { name: 'Accept' }).click();
  await expect(page.getByText(/The result is on task\/make-something-/)).toBeVisible();
});

test('what was written for an agent is still there after looking elsewhere', async ({ page, world }) => {
  await start(page, world);
  const wanted = page.getByRole('textbox', { name: 'What should be done?' });
  await wanted.fill('Please greet people');
  await openView(page, 'History');
  await openView(page, 'Tasks');
  await expect(wanted).toHaveValue('Please greet people');
  await begin(page, 'Please greet people', 'Claude Code', 'Ask me');
  await page.getByRole('alert').getByRole('button', { name: 'Allow' }).click();
  await expect(page.getByText('Ready to review').first()).toBeVisible();
  const more = page.locator('form textarea');
  await more.fill('And say goodbye');
  await openView(page, 'History');
  await openView(page, 'Tasks');
  await expect(more).toHaveValue('And say goodbye');
});

test('a new task is shown at once, and a list that failed is not an empty one', async ({ page, world }) => {
  await start(page, world);
  await page.getByRole('checkbox', { name: 'Work in a separate folder' }).check();
  await begin(page, 'Please greet people', 'Claude Code', 'Ask me');
  await expect(page.getByRole('alert')).toBeVisible();
  await page.getByRole('button', { name: 'New task' }).click();
  await page.getByRole('checkbox', { name: 'Work in a separate folder' }).check();
  await begin(page, 'Please say goodbye', 'Claude Code', 'Ask me');
  const shown = page.getByRole('heading', { level: 2, name: /^Please/ });
  await expect(shown).toHaveText('Please say goodbye');
  await expect(page.getByRole('list', { name: 'Tasks' }).getByRole('button')).toHaveCount(2);
  await expect(shown).toHaveText('Please say goodbye');

  await page.route(/\/tasks$/, (route) => route.fulfill({ status: 500, json: { code: 'io_failed', message: 'no' } }));
  await page.reload();
  await openView(page, 'Tasks');
  await expect(page.getByRole('button', { name: 'Try again' })).toBeVisible();
  await expect(page.getByText('No tasks yet')).toHaveCount(0);
});

test('the task on screen stays there when another one has news', async ({ page, world }) => {
  await start(page, world);
  const { projects } = await call(page, 'GET', '/projects');
  const tasks = `/projects/${projects[0].id}/tasks`;
  const begin = { agent: 'claude', permission: 'manual', tree: true, push: false, model: null, check: null };
  const first = await call(page, 'POST', tasks, { ...begin, text: 'Please greet people' });
  const second = await call(page, 'POST', tasks, { ...begin, text: 'Please say goodbye' });
  const asked = async (id: string) => (await call(page, 'GET', `${tasks}/${id}`)).steps.find((step: { kind: string }) => step.kind === 'request');
  await expect.poll(async () => (await asked(first.id)) && (await asked(second.id))).toBeTruthy();
  await page.reload();
  await openView(page, 'Tasks');
  const list = page.getByRole('list', { name: 'Tasks' }).getByRole('button');
  await expect(list).toHaveCount(2);
  const shown = page.getByRole('heading', { level: 2, name: /^Please/ });
  const before = await shown.textContent();
  const other = before === 'Please greet people' ? second.id : first.id;
  await call(page, 'POST', `${tasks}/${other}/answer`, { request: (await asked(other)).id, allow: true });
  // The other one comes first in the list now. "Allow" still belongs to this one.
  await expect(list.first()).not.toContainText(before!);
  await expect(shown).toHaveText(before!);
  await expect(page.getByRole('alert').getByRole('button', { name: 'Allow' })).toBeVisible();
});

test('says that the program was closed, and not that the user refused', async ({ page, world }) => {
  await start(page, world);
  await begin(page, 'Please greet people', 'Claude Code', 'Ask me');
  await expect(page.getByRole('alert').filter({ hasText: 'Claude Code asks for permission' })).toBeVisible();
  await page.goto(await world.startAgain());
  await openView(page, 'Tasks');
  await page.getByRole('button', { name: /Please greet people/ }).first().click();
  await expect(page.getByText('The task ended before you answered:')).toBeVisible();
  await expect(page.getByText('OwO! Git Agent was closed or restarted')).toBeVisible();
  await expect(page.getByText('Refused:')).toHaveCount(0);
});

test('says at once when Claude Code cannot reach its model', async ({ page, world }) => {
  await start(page, world);
  await begin(page, 'offline', 'Claude Code', 'Automatic');
  await expect(page.getByText('The agent cannot reach its model.')).toBeVisible();
  await expect(page.getByText('Failed').first()).toBeVisible();
});

test('shows subscriptions, warns, and counts what agents used', async ({ page, world, ui }) => {
  await start(page, world);
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByRole('tab', { name: 'AI services' }).click();
  const list = page.getByRole('list', { name: 'Subscriptions' });
  // Nothing is asked before somebody looks here.
  await expect(list.getByRole('listitem').filter({ hasText: 'Codex' })).toContainText('Week: 15% left');
  await expect(list.getByRole('listitem').filter({ hasText: 'Claude Code' })).toContainText('5 hours: 64% left');
  const warning = page.locator('.toast, .notice').filter({ hasText: 'Codex · Week: only 15% left' });
  await expect(warning).toBeVisible();
  // Orange like the label next to the bar. Red is for credit that is gone.
  await expect(warning).toHaveAttribute('role', 'status');
  // Both lists to choose from begin and end at the same line.
  const choices = page.getByRole('tabpanel', { name: 'AI services' }).getByRole('combobox');
  const [first, second] = [await choices.nth(0).boundingBox(), await choices.nth(1).boundingBox()];
  expect(Math.abs(first!.x + first!.width - second!.x - second!.width)).toBeLessThanOrEqual(1);
  if (ui === 'classic') expect(Math.abs(first!.x - second!.x)).toBeLessThanOrEqual(1);
  await check(page, `${ui}-services`);

  await list.getByRole('listitem').filter({ hasText: 'Codex' }).getByRole('button', { name: 'Set up' }).click();
  const dialog = page.getByRole('dialog').last();
  await dialog.getByLabel('Warn me when this much is left').selectOption('10');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await page.getByRole('tab', { name: 'Usage' }).click();
  const limits = page.getByRole('list', { name: 'Subscriptions' });
  await expect(limits.getByRole('listitem')).toHaveCount(3);
  await expect(limits.getByRole('listitem').filter({ hasText: 'Codex' })).not.toContainText('Running low');
  await expect(limits.getByRole('listitem').filter({ hasText: 'Week' }).last()).toContainText('12% left');
  const bars = limits.getByRole('meter').locator('> span');
  expect([await colourOf(bars.nth(0)), await colourOf(bars.nth(1)), await colourOf(bars.nth(2))]).toEqual(['red', 'green', 'red']);
  await page.getByRole('group', { name: 'Source' }).getByRole('button', { name: 'Tasks from here' }).click();
  await expect(page.getByText('No AI was used in this period')).toBeVisible();
  await check(page, `${ui}-plans`);
});
