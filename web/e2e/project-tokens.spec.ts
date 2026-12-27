import { mkdirSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { mistakes } from './client';
import { DAY, dayAgo, write } from './spent';
import { codexTalk } from './talks';
import { call, expect, open, openView, speak, test, type Repo, type World } from './world';

const now = () => Math.floor(Date.now() / 1000);

/** One request and its answers, so many days ago: 1000 new, 9000 from the cache, 500 written to it, and the output. */
function said(world: World, repo: Repo, id: string, title: string, answers: [daysAgo: number, output: number][]) {
  const cwd = realpathSync(repo.path);
  const at = (days: number) => new Date(Date.now() - days * DAY * 1000).toISOString();
  const usage = { input_tokens: 1000, cache_read_input_tokens: 9000, cache_creation_input_tokens: 500 };
  const lines = [
    { type: 'custom-title', customTitle: title },
    { parentUuid: null, type: 'user', uuid: `u-${id}`, timestamp: at(answers[0]![0]), sessionId: id, cwd, message: { content: title } },
    ...answers.map(([days, output], index) => ({
      parentUuid: null,
      type: 'assistant',
      timestamp: at(days),
      sessionId: id,
      cwd,
      entrypoint: 'cli',
      message: {
        id: `m-${id}-${index}`,
        model: 'claude-opus-5-6',
        content: [{ type: 'text', text: 'Done.' }],
        stop_reason: 'end_turn',
        usage: { ...usage, output_tokens: output },
      },
    })),
  ];
  const folder = join(world.folder, 'home/agents/claude/projects', cwd.replace(/[^a-zA-Z0-9]/g, '-'));
  mkdirSync(folder, { recursive: true });
  const file = join(folder, `${id}.jsonl`);
  writeFileSync(file, lines.map((line) => `${JSON.stringify(line)}\n`).join(''));
  return file;
}

/** The user committed something on each of these days. */
function committed(repo: Repo, daysAgo: number[]) {
  for (const days of daysAgo) repo.git('commit', '-q', '--allow-empty', '-m', 'chore: work', `--date=@${now() - days * DAY} +0000`);
}

const card = (page: Page) => page.locator('.tokens');
const line = (page: Page) => page.locator('.actors > .disclose > summary').first();
const rows = (page: Page) => page.locator('.tokens__list > li');

async function openCard(page: Page, board = 'Board') {
  await openView(page, board);
  // "Conversations" is the second one in every language, and stays chosen.
  await page.locator('.board-parts').getByRole('button').nth(1).click();
  // One line, until somebody wants to know more.
  await expect(card(page)).toBeHidden();
  await line(page).click();
  await expect(card(page)).toBeVisible();
}

async function start(page: Page, world: World, more: (repo: Repo) => void) {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  more(repo);
  await open(page, world, [repo]);
  const { projects } = await call(page, 'GET', '/projects');
  return projects[0].id as string;
}

/** Two conversations, a task that is gone, and a question to a model without a price. */
async function shop(page: Page, world: World) {
  let file = '';
  const id = await start(page, world, (repo) => {
    file = said(world, repo, 'a', 'Import the customers', [[3, 1000], [1, 2000]]);
    said(world, repo, 'b', 'Print the invoices', [[2, 500]]);
    committed(repo, [12, 10]);
  });
  const line = { project: id, local: false };
  const task = { input: 10, cached: 100, cache_write: 0, output: 5 };
  const chat = { input: 1000, cached: 0, cache_write: 0, output: 1000 };
  write(world, [
    { ...line, at: now() - 2 * DAY, provider: 'claude-code', model: 'claude-opus-5-6', feature: 'task', tokens: task, cost: 1, paid: 'plan' },
    { ...line, at: now() - 40 * DAY, provider: 'custom', model: 'house-model', feature: 'chat', tokens: chat, cost: null },
  ]);
  return { id, file };
}

test('a project says what it has used, in its four kinds', async ({ page, world, ui }) => {
  const { id, file } = await shop(page, world);
  await openCard(page);
  // 35,000 in the two conversations, 115 in the task that is gone, and 2000 for the question.
  await expect(line(page)).toHaveText('Tokens this project has used: at least 37.1K');
  await expect(card(page).locator('.tokens__total')).toContainText('At least 37.1K');
  await expect(card(page).getByTitle('37,115', { exact: true })).toBeVisible();
  // The kinds add up to the total, and the cheapest is named as such.
  for (const [kind, sum] of [['Newly read', '4K'], ['Written to the cache', '1.5K'], ['Output', '4.5K'], ['Read from the cache', '27.1K']]) {
    const part = card(page).locator('.tokens__kinds > div').filter({ hasText: kind! });
    await expect(part.locator('dd strong'), kind).toHaveText(sum!);
  }
  await expect(card(page)).toContainText('73% of it was read from the cache again.');
  // Not known is not nothing, and not a part of the total.
  await expect(card(page)).toContainText('What came before is unknown: you committed on 2 days before');
  await expect(card(page)).toContainText(/it would cost at least \$[\d.]+\. The price of 1 more request is unknown\. A subscription is not charged like this\./);
  await settled(page);
  await check(page, `${ui}-project-tokens`);

  await page.getByText('By month, model, agent and conversation').click();
  const division = page.getByRole('group', { name: 'Divide by' });
  await expect(rows(page).last()).toContainText(`${new Date(`${dayAgo(40)}T00:00:00Z`).toLocaleDateString('en', { month: 'long', year: 'numeric', timeZone: 'UTC' })}2K`);
  await division.getByRole('button', { name: 'Models' }).click();
  await expect(rows(page)).toHaveCount(2);
  await expect(rows(page).first()).toContainText('Opus 5.6Claude Code');
  await expect(rows(page).last()).toContainText('API price unknown');
  await division.getByRole('button', { name: 'Agents' }).click();
  await expect(rows(page).last()).toContainText('This program, such as “Ask AI”');
  await division.getByRole('button', { name: 'Top conversations' }).click();
  await expect(rows(page)).toHaveCount(2);
  await expect(rows(page).first()).toContainText('24K');
  await expect(rows(page).first()).toContainText('2K newly read · 1K written to the cache · 3K output · 18K read from the cache');
  await settled(page);
  await check(page, `${ui}-project-tokens-talks`);
  await rows(page).first().getByRole('button', { name: 'Import the customers' }).click();
  const window = page.getByRole('dialog', { name: 'Import the customers' });
  await expect(window).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(window).toHaveCount(0);

  const before = await call(page, 'GET', `/projects/${id}/tokens?offset=0`);
  expect(mistakes('ProjectTokens', before)).toEqual([]);
  expect(before.total.requests).toBe(5);
  expect(before.total.tokens).toEqual({ input: 4010, cache_write: 1500, output: 4505, cached: 27_100 });
  // Claude Code deletes its records after a while. What was counted stays.
  rmSync(file);
  await page.waitForTimeout(1100);
  await page.reload();
  await openCard(page);
  await expect(card(page).locator('.tokens__total')).toContainText('At least 37.1K');
  await page.getByText('By month, model, agent and conversation').click();
  await division.getByRole('button', { name: 'Top conversations' }).click();
  await expect(rows(page).first()).toContainText('Not in the list of conversations');
  await expect(rows(page).first().getByRole('button')).toHaveCount(0);
  const after = await call(page, 'GET', `/projects/${id}/tokens?offset=0`);
  expect(after.total).toEqual(before.total);
});

test('the time before the first record is an estimate of its own', async ({ page, world, ui }) => {
  await start(page, world, (repo) => {
    said(world, repo, 'a', 'Import the customers', [[7, 1500]]);
    committed(repo, [12, 10, 7, 6, 5, 4, 3, 2]);
  });
  await openCard(page);
  await expect(card(page).locator('.tokens__total')).toContainText('At least 12K');
  await expect(card(page)).toContainText('you committed on 2 days before');
  await expect(card(page)).toContainText('used 2K on average, so it may be about 4K more. The total does not include it.');
  await settled(page);
  await check(page, `${ui}-project-tokens-estimate`);
});

test('without permission it says what is missing, and where to allow it', async ({ page, world, ui }) => {
  await start(page, world, (repo) => {
    said(world, repo, 'a', 'Import the customers', [[1, 500]]);
    codexTalk(world, repo, 'x', { request: 'Print the invoices', reply: 'Printed.' });
  });
  await openCard(page);
  await expect(card(page).locator('.tokens__total')).toContainText('At least 11K');
  await expect(card(page).locator('.tokens__missing')).toHaveCount(0);

  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), read_codex: false });
  await page.reload();
  await openCard(page);
  await expect(card(page)).toContainText('Conversations of Codex are missing, because you have not allowed reading them.');
  await settled(page);
  await check(page, `${ui}-project-tokens-missing`);

  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), read_claude: false });
  await page.reload();
  await openCard(page);
  await expect(line(page)).toHaveText('Tokens this project has used: no record so far');
  await expect(card(page)).toContainText('No record of any tokens so far.');
  await expect(card(page)).toContainText('Conversations of Claude Code, Codex are missing');
  await expect(card(page).locator('.tokens__total')).toHaveCount(0);
  await card(page).getByRole('button', { name: 'Allow in the settings' }).click();
  await expect(page.getByRole('dialog').getByRole('tab', { name: 'Board', selected: true })).toBeVisible();
});

test('the numbers fit everywhere', async ({ page, world, ui }) => {
  test.slow();
  await shop(page, world);
  for (const look of [
    { language: 'en', scheme: 'light', width: 320, board: 'Board' },
    { language: 'de', scheme: 'dark', width: 320, board: 'Board' },
    { language: 'zh-CN', scheme: 'light', width: 320, board: '看板' },
    { language: 'de', scheme: 'light', width: 860, board: 'Board' },
    { language: 'zh-CN', scheme: 'dark', width: 1360, board: '看板' },
  ] as const) {
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize({ width: 1360, height: 860 });
    await speak(page, look.language);
    await openCard(page, look.board);
    await page.setViewportSize({ width: look.width, height: 860 });
    await expect(card(page).locator('.tokens__kinds')).toBeVisible();
    await settled(page);
    const name = `${ui}-project-tokens-${look.language}-${look.width}`;
    await check(page, name);
    await card(page).locator('summary').click();
    for (const at of [0, 3]) {
      await card(page).locator('.tokens__more').getByRole('group').getByRole('button').nth(at).click();
      await rows(page).last().scrollIntoViewIfNeeded();
      await settled(page);
      await check(page, `${name}-${at ? 'talks' : 'months'}`);
    }
  }
});
