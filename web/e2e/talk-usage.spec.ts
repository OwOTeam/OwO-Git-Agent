import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, openSync, closeSync, realpathSync, rmdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { mistakes } from './client';
import { DAY, dayAgo, openUsage, start, write } from './spent';
import { answered, damaged } from './talks';
import { call, expect, speak, test, type World } from './world';

/** Conversations in a terminal and in the desktop program: one in the project, continued, and one elsewhere. */
function held(world: World) {
  const shop = realpathSync(join(world.projects, 'shop'));
  const shared = { id: 'm2', daysAgo: 1, output: 2000 };
  answered(world, shop, 'first', [{ id: 'm1', daysAgo: 3, output: 1000 }, shared]);
  answered(world, shop, 'second', [shared, { id: 'm3', daysAgo: 1, output: 500_000, entrypoint: 'claude-desktop' }]);
  const model = 'claude-that-nobody-has-a-price-for-20270101';
  answered(world, '/somewhere/else', 'third', [{ id: 'm4', daysAgo: 0, output: 400, model }]);
}

const source = (page: Page, name: string) => page.getByRole('group', { name: 'Source' }).getByRole('button', { name, exact: true });

/** The group is there, and everything is read. */
async function openTalks(page: Page) {
  await openUsage(page);
  await source(page, 'Elsewhere').click();
  await expect(page.locator('.usage-total')).toContainText('Requests4');
}

test('conversations elsewhere have a group of their own', async ({ page, world, ui }) => {
  const id = await start(page, world);
  held(world);
  // What was really paid, and must stay what it is.
  const now = Math.floor(Date.now() / 1000);
  const tokens = { input: 10, cached: 0, cache_write: 0, output: 10 };
  const paid = { at: now - DAY, project: id, provider: 'anthropic', model: 'claude-sonnet-5-6', local: false, feature: 'chat', tokens, cost: 5_000_000_000 };
  write(world, [paid]);
  await openTalks(page);

  const list = (name: string) => page.getByRole('list', { name, exact: true });
  const row = (name: string, text: string) => list(name).getByRole('listitem').filter({ hasText: text });
  await expect(list('By project').getByRole('listitem')).toHaveCount(2);
  await expect(row('By project', 'shop')).toContainText('3 requests');
  await expect(row('By project', 'Other folders')).toContainText('1 request');
  await expect(row('By program', 'Terminal')).toContainText('Claude Code');
  await expect(row('By program', 'Desktop app')).toContainText('510K tokens');
  // Always marked as what it would have cost, and unknown is not nothing.
  await expect(row('By program', 'Desktop app')).toContainText('about $10.01 through the API');
  await expect(row('By model', 'claude-that-nobody')).toContainText('API price unknown');
  await expect(page.getByText('The API price of 1 request is unknown.')).toBeVisible();
  await expect(page.locator('.usage-total')).toContainText('Through the APIat least $');
  await check(page, `${ui}-talk-usage`);

  // The calendar shows tokens first, and amounts only under their real name.
  await page.getByRole('group', { name: 'Period', exact: true }).getByRole('button', { name: '7 days' }).click();
  await expect(page.locator('.heat [data-range]')).toHaveCount(7);
  await expect(page.locator('.heat__scale')).toContainText('Tokens');
  const day = page.locator(`[data-day="${dayAgo(1)}"]`);
  await day.hover();
  await expect(page.locator('.heat').getByRole('status')).toContainText('522K tokens');
  await page.getByRole('group', { name: 'What is counted' }).getByRole('button', { name: 'API price' }).click();
  await expect(page.getByRole('application', { name: /would have cost through the API/ })).toBeVisible();
  await expect(page.locator('.heat__scale')).toContainText('API price (USD)');
  await expect(page.locator('.heat__legend')).toContainText('API price unknown');
  await page.locator(`[data-day="${dayAgo(0)}"]`).click();
  await expect(page.locator('.usage-day .usage-total')).toContainText('API price unknown');
  await day.hover();
  await expect(page.locator('.heat').getByRole('status')).toContainText('through the API');
  await day.click();
  await page.mouse.move(0, 0);
  await expect(page.locator('.usage-day .usage-total')).toContainText('Requests2');
  await expect(list('By project').getByRole('listitem')).toHaveCount(1);
  await settled(page);
  await check(page, `${ui}-talk-usage-day`);
  await page.getByRole('button', { name: 'Day before' }).click();
  await expect(page.locator('.usage-day')).toContainText('No AI was used on this day');

  // The money knows nothing of it.
  await source(page, 'This program').click();
  await page.getByRole('button', { name: 'Back to the totals' }).click();
  await expect(page.locator('.usage-total')).toContainText('$5.00');
  await expect(page.locator('.usage-total')).toContainText('Requests1');
});

test('without permission there is no such group', async ({ page, world, ui }) => {
  await start(page, world);
  held(world);
  await openTalks(page);
  const kept = join(world.folder, 'home/talk-usage/claude');
  expect(existsSync(kept)).toBe(true);
  const only = page.getByText('Only conversations of Codex are counted.');
  await expect(only).toHaveCount(0);

  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), read_claude: false });
  expect(existsSync(kept)).toBe(false);
  await page.reload();
  await openUsage(page);
  await source(page, 'Elsewhere').click();
  await expect(page.getByText('No conversations elsewhere in this period')).toBeVisible();
  await expect(only).toBeVisible();
  await check(page, `${ui}-talk-usage-none`);

  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), read_codex: false });
  await page.reload();
  await openUsage(page);
  await expect(source(page, 'Tasks from here')).toBeVisible();
  await expect(source(page, 'Elsewhere')).toHaveCount(0);
  // Whoever looks for it learns where to allow it.
  await source(page, 'Tasks from here').click();
  await expect(page.getByText(/^Conversations in a terminal or the desktop app are not included/)).toBeVisible();
  expect(await call(page, 'GET', '/usage/talks?days=7&offset=0')).toMatchObject({ agents: [], reading: null, total: { requests: 0 } });
});

test('says that it is still reading, and looks again', async ({ page, world, ui }) => {
  await start(page, world);
  held(world);
  let reading: { done: number; all: number } | null = { done: 120, all: 2000 };
  await page.route('**/api/v1/usage/talks?*', async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), reading } });
  });
  await openTalks(page);
  const note = page.getByText('Reading the conversations, 120 of 2000 so far.');
  await expect(note).toBeVisible();
  await check(page, `${ui}-talk-usage-reading`);
  // Within seconds, not only with the next minute.
  reading = null;
  await expect(note).toHaveCount(0, { timeout: 8000 });
});

test('the real service says that it is still reading', async ({ page, world }) => {
  await start(page, world);
  held(world);
  // Reading waits until somebody opens the other end of the pipe. It lies among
  // the tasks of a project that is not in the list, where nobody else looks.
  const folder = join(world.folder, 'home/tasks/a-project-that-was-removed');
  mkdirSync(folder, { recursive: true });
  const pipe = join(folder, 'slow.json');
  execFileSync('mkfifo', [pipe]);
  await openUsage(page);
  await source(page, 'Elsewhere').click();
  const note = page.getByText('Looking for conversations. The numbers still grow.');
  await expect(note).toBeVisible();
  // Nobody knows yet whether there are some.
  await expect(page.getByText('No conversations elsewhere in this period')).toHaveCount(0);
  const end = openSync(pipe, 'w');
  rmSync(pipe);
  closeSync(end);
  // The page looks again by itself.
  await expect(page.locator('.usage-total')).toContainText('Requests4', { timeout: 10_000 });
  await expect(note).toHaveCount(0);
});

test('says what could not be read, and tries again', async ({ page, world, ui }) => {
  test.slow();
  await start(page, world);
  held(world);
  // Neither of them is what its name says.
  const wrong = join(world.folder, 'home/talk-usage/claude/2020-01.jsonl');
  mkdirSync(wrong, { recursive: true });
  damaged(world);
  await openUsage(page);
  await source(page, 'Elsewhere').click();
  await expect(page.getByText(/^The usage of Claude Code could not be read completely/)).toBeVisible();
  await expect(page.getByText('1 record of a conversation could not be read and is not included.')).toBeVisible();
  await expect(page.getByText('No conversations elsewhere in this period')).toHaveCount(0);
  await check(page, `${ui}-talk-usage-failed`);
  for (const look of [
    { language: 'de', scheme: 'dark', settings: 'Einstellungen', usage: 'Nutzung', talks: 'Anderswo', failed: /^Die Nutzung von Claude Code/ },
    { language: 'zh-CN', scheme: 'light', settings: '设置', usage: '用量', talks: '外面的对话', failed: /^没能完整读取 Claude Code/ },
  ] as const) {
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize({ width: 1360, height: 860 });
    await speak(page, look.language);
    await page.getByRole('button', { name: look.settings }).first().click();
    await page.getByRole('tab', { name: look.usage }).click();
    await page.getByRole('button', { name: look.talks, exact: true }).click();
    await page.setViewportSize({ width: 320, height: 860 });
    await expect(page.getByText(look.failed)).toBeVisible();
    await check(page, `${ui}-talk-usage-failed-${look.language}-320`);
  }

  rmdirSync(wrong);
  // What was read less than a second ago is not read again.
  await page.waitForTimeout(1100);
  await page.setViewportSize({ width: 1360, height: 860 });
  await speak(page, 'en');
  await openTalks(page);
  await expect(page.getByText(/^The usage of Claude Code could not be read completely/)).toHaveCount(0);
});

test('answers as the contract says', async ({ page, world, ui }) => {
  test.skip(ui !== 'classic', 'does not depend on the interface');
  await start(page, world);
  held(world);
  const asked = page.waitForRequest((request) => request.url().includes('/usage/talks?'));
  await openTalks(page);
  // A day in summer can have another clock than one in winter.
  const own = await page.evaluate(() => Intl.DateTimeFormat().resolvedOptions().timeZone);
  expect(new URL((await asked).url()).searchParams.get('zone')).toBe(own);
  for (const zone of ['Europe/Berlin', 'Nowhere/Land', '']) {
    expect(await call(page, 'GET', `/usage/talks?days=371&offset=60&zone=${zone}`), zone).toMatchObject({ total: { requests: 4 } });
  }
  const year = await call(page, 'GET', '/usage/talks?days=371&offset=60');
  expect(mistakes('TalkUsage', year)).toEqual([]);
  expect(year).toMatchObject({ agents: ['claude', 'codex'], failed: [], unread: 0, total: { requests: 4 } });
  expect(year.programs).toHaveLength(2);
  for (const wrong of ['offset=0', 'days=0&offset=0', 'days=7&day=2026-12-24&offset=0', 'day=today&offset=0']) {
    await expect(call(page, 'GET', `/usage/talks?${wrong}`), wrong).rejects.toThrow('bad_request');
  }
});

test('the group fits everywhere', async ({ page, world, ui }) => {
  test.slow();
  await start(page, world);
  held(world);
  for (const look of [
    { language: 'en', scheme: 'light', width: 320, settings: 'Settings', usage: 'Usage', talks: 'Elsewhere' },
    { language: 'de', scheme: 'dark', width: 320, settings: 'Einstellungen', usage: 'Nutzung', talks: 'Anderswo' },
    { language: 'zh-CN', scheme: 'light', width: 320, settings: '设置', usage: '用量', talks: '外面的对话' },
    { language: 'de', scheme: 'light', width: 1360, settings: 'Einstellungen', usage: 'Nutzung', talks: 'Anderswo' },
    { language: 'zh-CN', scheme: 'dark', width: 1360, settings: '设置', usage: '用量', talks: '外面的对话' },
  ] as const) {
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize({ width: 1360, height: 860 });
    await speak(page, look.language);
    await page.getByRole('button', { name: look.settings }).first().click();
    await page.getByRole('tab', { name: look.usage }).click();
    await page.getByRole('button', { name: look.talks, exact: true }).click();
    await page.setViewportSize({ width: look.width, height: 860 });
    await expect(page.locator('.usage-total')).toBeVisible();
    const name = `${ui}-talk-usage-${look.language}-${look.width}`;
    await check(page, name);
    const lists = page.locator('.usage-list');
    await lists.last().scrollIntoViewIfNeeded();
    await check(page, `${name}-lists`);
    await page.locator('.heat__area').press('End');
    await page.keyboard.press('Enter');
    await expect(page.locator('.usage-day .usage-total')).toBeVisible();
    await settled(page);
    await check(page, `${name}-day`);
  }
});
