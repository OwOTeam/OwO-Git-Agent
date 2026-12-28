import type { Page } from '@playwright/test';
import { check } from './checks';
import { runs, settingsOf, shop, stopAll, withHooks } from './holds';
import { CALM, limits, readAgain, teller } from './limits';
import { call, expect, open, openView, test } from './world';
import { desks, needs } from './workshop';

const messages = (page: Page) => page.locator('.toast, .notice').filter({ hasText: /reached your \d+% reserve/ });
const notice = (page: Page) => messages(page).filter({ has: page.getByRole('button', { name: 'Keep using' }) });
const focus = (page: Page) => page.evaluate(() => { window.dispatchEvent(new Event('focus')); });

test.afterEach(stopAll);

async function settings(page: Page) {
  await page.getByRole('button', { name: 'Settings', exact: true }).first().click();
  await page.getByRole('tab', { name: 'AI services' }).click();
  const row = page.getByRole('list', { name: 'Subscriptions' }).getByRole('listitem').filter({ hasText: 'Claude Code' });
  await row.getByRole('button', { name: 'Set up' }).click();
  return page.getByRole('dialog').last();
}

test('one notice and one desk item, then a task still needs explicit permission', async ({ page, world, ui }) => {
  const say = teller(world);
  say(36, CALM.left);
  limits(world, { claude: [CALM] });
  await desks(page, world);
  say(90, CALM.left);
  await readAgain(page);
  await expect(notice(page)).toContainText('Claude Code reached your 10% reserve, so tasks here are on hold.');
  await expect(notice(page)).toContainText('Resets');
  await expect(needs(page)).toContainText('Claude Code reached your 10% reserve');
  await check(page, `${ui}-reserve-desks`);
  await focus(page);
  await expect(messages(page)).toHaveCount(1);
  await notice(page).getByRole('button', { name: 'Got it' }).click();
  await expect(notice(page)).toHaveCount(0);
  await expect(needs(page)).not.toContainText('reserve');
  await page.reload();
  await openView(page, 'Tasks');
  await page.getByRole('textbox', { name: 'What should be done?' }).fill('Please check the notes');
  await page.getByRole('group', { name: 'Agent' }).getByRole('button', { name: 'Claude Code' }).click();
  const form = page.locator('.new-task');
  const start = form.getByRole('button', { name: 'Start task', exact: true });
  await expect(start).toBeDisabled();
  await expect(form).toContainText('Your reserve has been reached. Resets');
  await expect(notice(page)).toHaveCount(0);
  await check(page, `${ui}-reserve-before-task`);
  await form.getByRole('button', { name: 'Keep using' }).click();
  await expect(start).toBeEnabled();

  const dialog = await settings(page);
  await expect(dialog).toContainText('Allowed until reset');
  await dialog.getByRole('button', { name: 'Revoke permission' }).click();
  await expect(dialog).not.toContainText('Allowed until reset');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await expect(start).toBeDisabled();
  await expect(notice(page)).toHaveCount(0);
});

test('one terminal hook, independent choices for Git and the reserve', async ({ page, world, ui }) => {
  withHooks(world);
  const repo = shop(world);
  await open(page, world, [repo]);
  for (const agent of ['claude', 'codex']) await call(page, 'PUT', `/plans/${agent}`, { watched: false });
  await readAgain(page);
  const dialog = await settings(page);
  const connect = dialog.getByRole('button', { name: 'Connect hook…' });
  await connect.click();
  const preview = page.getByRole('dialog', { name: 'Connect Claude Code for reserve checks' });
  await expect(preview).toContainText(settingsOf(world));
  await expect(preview.getByRole('region', { name: 'What is added' })).toContainText('agent-hold claude');
  await expect(preview).toContainText('terminal commands in any project');
  await check(page, `${ui}-reserve-hook`);
  await preview.getByRole('button', { name: 'Cancel' }).click();
  await expect(connect).toBeVisible();
  await connect.click();
  await preview.getByRole('button', { name: 'Write it and connect' }).click();
  await expect(dialog).toContainText('Applies to tasks here and terminal commands from Claude Code.');
  await dialog.getByLabel('Keep for yourself (week, %)').fill('12');
  await dialog.getByLabel('When your reserve is reached').selectOption('warn');
  await dialog.getByRole('button', { name: 'Save' }).click();
  const warning = notice(page);
  await expect(warning).toContainText('Claude Code reached your 12% reserve.');
  await expect(warning).not.toContainText('stop');
  // Use the hook exactly as it was written, without any Git project switched on.
  const checkLine = (line: string) => runs(world, repo, line).told;
  expect((await checkLine('npm test')).decision).toBeNull();
  await call(page, 'PUT', '/plans/claude', { stop_at_reserve: true });
  expect(await checkLine('npm test')).toMatchObject({ decision: 'deny', reason: expect.stringContaining('12%') });
  expect((await checkLine('git status')).decision).toBeNull();
  expect((await checkLine('git add a.txt && git commit -m done')).decision).toBeNull();
  expect((await checkLine('git status && npm test')).decision).toBe('deny');
  await warning.getByRole('button', { name: 'Keep using' }).click();
  await expect(warning).toHaveCount(0);
  expect((await checkLine('npm test')).decision).toBeNull();
  await call(page, 'PUT', '/plans/claude', { stop_at_reserve: false });
  expect(await call(page, 'GET', '/agents/hooks')).toMatchObject({
    held: [], holds: expect.arrayContaining([expect.objectContaining({ agent: 'claude', state: 'on' })]),
  });
  const list = page.getByRole('list', { name: 'Ask me before agents outside use Git' });
  const row = list.getByRole('listitem').filter({ hasText: 'Claude Code' });
  await expect(row).toContainText('Disconnecting disables both reserve checks and Git prompts');
  await row.getByRole('button', { name: 'Disconnect Claude Code from questions' }).click();
  await expect(row).toContainText('Does not ask');
  await page.keyboard.press('Escape');
  const again = await settings(page);
  await expect(again.getByLabel('When your reserve is reached')).toHaveValue('warn');
  await expect(again).toContainText('Allowed until reset');
  await again.getByLabel('When your reserve is reached').selectOption('stop');
  await expect(again).toContainText('Can’t stop Claude Code outside this app yet.');
});

test('a task finishes its current file and waits before another turn', async ({ page, world, ui }) => {
  withHooks(world);
  const repo = shop(world);
  await open(page, world, [repo]);
  const { projects } = await call(page, 'GET', '/projects');
  await call(page, 'PUT', `/projects/${projects[0].id}`, { ...projects[0], agent_policy: 'allow' });
  await call(page, 'PUT', '/plans/codex', { watched: false });
  await page.reload();
  await openView(page, 'Tasks');
  await page.getByRole('textbox', { name: 'What should be done?' }).fill('write a file');
  await page.getByRole('group', { name: 'Agent' }).getByRole('button', { name: 'Codex' }).click();
  await page.getByRole('group', { name: 'Permissions' }).getByRole('button', { name: 'Ask me' }).click();
  await page.getByRole('button', { name: 'Start task', exact: true }).click();
  const allow = page.getByRole('alert').getByRole('button', { name: 'Allow' });
  await expect(allow).toBeVisible();
  await call(page, 'PUT', '/plans/codex', { keep_week: 15 });
  await focus(page);
  await notice(page).getByRole('button', { name: 'Got it' }).click();
  await allow.click();
  await expect(page.getByText('Reserve reached', { exact: true })).toBeVisible();
  expect(repo.read('hello.txt')).toBe('hello\n');
  await page.getByRole('textbox', { name: 'What should be different?' }).fill('add a note');
  const send = page.getByRole('button', { name: 'Send', exact: true });
  await expect(send).toBeDisabled();
  await check(page, `${ui}-reserve-paused`);
  await page.locator('.task').getByRole('button', { name: 'Keep using' }).click();
  await expect(send).toBeEnabled();
  await send.click();
  await expect(page.locator('.task__title')).toContainText('Ready to review');
});

test('a connected caller checks the other subscription even without a hook on the target', async ({ page, world }) => {
  withHooks(world);
  const repo = shop(world);
  await open(page, world, [repo]);
  await call(page, 'PUT', '/agents/claude/hold', { on: true });
  await readAgain(page);
  const line = (command: string) => runs(world, repo, command).told;
  const launch = "env A=b nohup bash -lc 'codex exec review'";
  expect((await line(launch)).decision).toBeNull();
  const stopped = await call(page, 'PUT', '/plans/codex', { keep_week: 15 });
  expect(stopped.hold_connected).toBe(false);
  expect(await line(launch)).toMatchObject({ decision: 'deny', reason: expect.stringContaining('Codex') });
  expect((await line('codex resume abc')).decision).toBe('deny');
  expect((await line('echo codex exec review')).decision).toBeNull();
  expect((await line('npm test')).decision).toBeNull();
  await call(page, 'PUT', '/plans/codex', { seen_reset: stopped.reserve.resets_at, allow_until_reset: true });
  expect((await line(launch)).decision).toBeNull();
  await call(page, 'PUT', '/plans/claude', { keep_week: 13 });
  expect((await line('npm test')).decision).toBe('deny');
  expect((await line(launch)).decision).toBeNull();
});
