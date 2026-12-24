import { appendFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check, colourOf } from './checks';
import { call, expect, open, test, useModel, type World } from './world';

const dialog = (page: Page) => page.getByRole('dialog').last();
const DAY = 24 * 60 * 60;

/** A day as the calendar names it. Days begin at midnight here, not in London:
 * shortly after midnight, that is not the same day. */
const dayAgo = (back: number) => new Date(Date.now() - back * DAY * 1000).toLocaleDateString('sv');

/** What an earlier month could look like, written as the program writes it. */
function earlier(world: World, project: string) {
  const now = Math.floor(Date.now() / 1000);
  const line = (
    days: number,
    provider: string,
    model: string,
    feature: string,
    input: number,
    cost: number | null,
  ) => ({
    at: now - days * DAY,
    project: feature === 'test' ? '' : project,
    provider,
    model,
    local: provider === 'ollama',
    feature,
    tokens: { input, cached: input * 2, cache_write: 0, output: 900 },
    cost,
  });
  const lines = [
    ...Array.from({ length: 24 }, (_, at) =>
      line(at, 'anthropic', 'claude-sonnet-5-6', 'chat', 9000 + at * 400, 28_000_000 + at * 900_000),
    ),
    ...Array.from({ length: 12 }, (_, at) =>
      line(at * 2, 'deepseek', 'deepseek-flash', 'commit_message', 4000, 2_160_000),
    ),
    line(3, 'ollama', 'qwen3:8b', 'board', 12_000, 0),
    line(5, 'custom', 'house-model', 'conflict', 5000, null),
    line(6, 'custom', 'house-model', 'test', 20, null),
    // Agents are counted for themselves.
    line(2, 'codex', 'gpt-codex', 'task', 7000, null),
    line(2, 'claude-code', 'claude-opus-5-6', 'task', 30_000, null),
  ];
  const folder = join(world.folder, 'home/usage');
  mkdirSync(folder, { recursive: true });
  const months = new Map<string, string>();
  for (const item of lines) {
    const month = new Date(item.at * 1000).toISOString().slice(0, 7);
    months.set(month, `${months.get(month) ?? ''}${JSON.stringify(item)}\n`);
  }
  for (const [month, text] of months) writeFileSync(join(folder, `${month}.jsonl`), text);
}

/** Balances of a day two days ago, and one from the evening before. */
function credit(world: World) {
  const folder = join(world.folder, 'home/credit');
  mkdirSync(folder, { recursive: true });
  const midnight = new Date(`${dayAgo(2)}T00:00`).getTime() / 1000;
  const seen = (at: number, amount: number) => ({
    at: midnight + at,
    provider: 'deepseek',
    key: 'main',
    currency: 'CNY',
    amount: amount * 1e9,
  });
  for (const line of [seen(-600, 50), seen(3600, 48), seen(7200, 46.5), seen(9000, 66.5)]) {
    const month = new Date(line.at * 1000).toISOString().slice(0, 7);
    appendFileSync(join(folder, `${month}.jsonl`), `${JSON.stringify(line)}\n`);
  }
}

async function start(page: Page, world: World) {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  const { projects } = await call(page, 'GET', '/projects');
  return projects[0].id as string;
}

async function openUsage(page: Page) {
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByRole('tab', { name: 'Usage' }).click();
}

test('shows what the models used and cost, and takes a price of one’s own', async ({ page, world, ui }) => {
  const id = await start(page, world);
  await openUsage(page);
  await expect(page.getByText('No AI was used in this period')).toBeVisible();
  earlier(world, id);
  await page.reload();
  await openUsage(page);

  const total = page.locator('.usage-total');
  await expect(total).toContainText('at least $0.95');
  await expect(total).toContainText('Requests39');
  const models = page.getByRole('list', { name: 'By model' });
  await expect(models.getByRole('listitem')).toHaveCount(4);
  await expect(models.getByRole('listitem').first()).toContainText('claude-sonnet-5-6');
  await expect(models.getByRole('listitem').first()).toContainText('$2 sent, $0.10 cached, $10 received');
  await expect(models.getByRole('listitem').filter({ hasText: 'qwen3:8b' })).toContainText('Free');
  await expect(page.getByRole('list', { name: 'By project' })).toContainText('Not about a project');
  await check(page, `${ui}-usage`);

  // A price that is entered later counts for what had none.
  const house = models.getByRole('listitem').filter({ hasText: 'house-model' });
  await expect(house).toContainText('Cost unknown');
  await house.getByRole('button', { name: 'Change the price of house-model' }).click();
  const save = dialog(page).getByRole('button', { name: 'Save' });
  await expect(save).toBeDisabled();
  await dialog(page).getByLabel('Sent', { exact: true }).fill('1,5');
  await dialog(page).getByLabel('Received').fill('6');
  await check(page, `${ui}-usage-price`);
  await save.click();
  await expect(house).toContainText('Your price');
  await expect(house).not.toContainText('Cost unknown');
  await expect(total).not.toContainText('at least');

  // The calendar shows a year, and the period below it stays as it is.
  await page
    .getByRole('button', { name: '7 days' })
    .or(page.getByRole('radio', { name: '7 days' }))
    .first()
    .click();
  await expect(total).toContainText('Requests14');
  await expect(page.locator('.heat__area .heat__slot:not([data-level="0"])')).toHaveCount(24);
});

test('a day of the calendar shows its usage and credit', async ({ page, world, ui }) => {
  const id = await start(page, world);
  earlier(world, id);
  credit(world);
  await call(page, 'PUT', '/providers/deepseek', { base_url: 'http://127.0.0.1:9', model: 'large', key: 'test-only' });
  await page.reload();
  await openUsage(page);
  const calendar = page.getByRole('application', { name: /^Cost per day/ });
  const cell = (back: number) => calendar.locator(`[data-day="${dayAgo(back)}"]`);
  const title = (back: number) =>
    new Intl.DateTimeFormat('en', { dateStyle: 'full', timeZone: 'UTC' }).format(new Date(dayAgo(back)));

  await cell(2).hover();
  await expect(page.locator('.heat__tip')).toContainText('$0.032');
  await expect(page.locator('.heat__tip')).toContainText('2 requests');
  await cell(2).click();
  await expect(page.getByRole('heading', { name: title(2) })).toBeInViewport();
  const total = page.locator('.usage-total');
  await expect(total).toContainText('Requests2');
  await expect(total).toContainText('From the cache27.6K');
  await expect(page.getByRole('list', { name: 'By model' }).getByRole('listitem')).toHaveCount(2);
  const left = page.getByRole('list', { name: 'Credit on that day' });
  await expect(left).toContainText('¥50.00 at the start · ¥3.50 used · ¥20.00 paid in');
  await expect(left).toContainText('¥66.50 left');
  await check(page, `${ui}-usage-day`);

  await page.getByRole('button', { name: 'Day before' }).click();
  await expect(page.getByRole('heading', { name: title(3) })).toBeVisible();
  await expect(page.getByRole('list', { name: 'By model' })).toContainText('qwen3:8b');
  await expect(left).toContainText('¥50.00 left');
  await page.getByRole('button', { name: 'Day before' }).click();
  await expect(page.getByRole('heading', { name: title(4) })).toBeVisible();
  await expect(page.getByText('Nothing is known about the credit on this day')).toBeVisible();

  // The same with the keyboard: to today, a week back, and look.
  await calendar.press('End');
  await expect(page.locator('.heat__tip')).toContainText('$');
  await calendar.press('ArrowLeft');
  await calendar.press('Enter');
  await expect(page.getByRole('heading', { name: title(7) })).toBeVisible();
  await calendar.press('Home');
  await calendar.press('Enter');
  await expect(page.locator('.usage-day')).toContainText('No AI was used on this day');
  await expect(page.getByRole('button', { name: 'Day before' })).toBeDisabled();
  await page.getByRole('button', { name: 'Back to the totals' }).click();
  await expect(total).toContainText('Requests39');
});

test('the calendar shows agents without a price', async ({ page, world, ui }) => {
  const id = await start(page, world);
  earlier(world, id);
  credit(world);
  await page.reload();
  await openUsage(page);
  await page.getByRole('group', { name: 'Source' }).getByRole('button', { name: 'Agents' }).click();
  const calendar = page.getByRole('application', { name: /^Tokens per day/ });
  await expect(calendar.locator('.heat__slot:not([data-level="0"])')).toHaveCount(1);
  const total = page.locator('.usage-total');
  await expect(total).toContainText('Requests2');
  await expect(total).not.toContainText('Cost');
  await calendar.locator(`[data-day="${dayAgo(2)}"]`).click();
  const agents = page.getByRole('list', { name: 'By agent' });
  await expect(agents.getByRole('listitem')).toHaveCount(2);
  await expect(agents.getByRole('listitem').first()).toContainText('Claude Code');
  await expect(agents).not.toContainText('Cost unknown');
  await expect(page.getByRole('list', { name: 'Credit on that day' })).toHaveCount(0);
  await expect(page.getByText('Nothing is known about the credit')).toHaveCount(0);
  await check(page, `${ui}-usage-agents`);
});

test('the usage fits everywhere', async ({ page, world, ui }) => {
  const id = await start(page, world);
  earlier(world, id);
  const looks = [
    { language: 'zh-CN', scheme: 'dark', width: 1360, settings: '设置', usage: '用量' },
    { language: 'de', scheme: 'light', width: 390, settings: 'Einstellungen', usage: 'Nutzung' },
    { language: 'zh-CN', scheme: 'light', width: 320, settings: '设置', usage: '用量' },
  ] as const;
  for (const look of looks) {
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize({ width: look.width, height: 860 });
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language: look.language });
    await page.reload();
    if (look.width < 1000) await page.locator('header button:visible, .top .icon-btn:visible').first().click();
    await page.getByRole('button', { name: look.settings }).first().click();
    await page.getByRole('tab', { name: look.usage }).click();
    await expect(page.locator('.usage-total')).toBeVisible();
    await check(page, `${ui}-usage-${look.language}-${look.width}`);
    await page.locator('.heat__area').press('End');
    await page.keyboard.press('Enter');
    await expect(page.locator('.usage-day .usage-total')).toBeVisible();
    await check(page, `${ui}-usage-day-${look.language}-${look.width}`);
  }
});

test('a project can have a model of its own for questions', async ({ page, world, model, ui }) => {
  await start(page, world);
  await useModel(page, model);
  await call(page, 'PUT', '/providers/ollama', { base_url: model.url, model: 'small', key: null });
  model.reply = 'First answer';
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await page.getByLabel('Your question').fill('Why?');
  await page.getByRole('button', { name: 'Send' }).click();
  const line = page.locator('.source-line');
  await expect(line).toHaveText('large · 1,210 tokens · Free');

  const button = page.getByRole('button', { name: /^Model that answers/ });
  await expect(button).toContainText('large');
  await button.click();
  await expect(dialog(page).getByRole('radio', { name: /The usual model/ })).toBeChecked();
  const ollama = dialog(page).getByRole('radiogroup', { name: 'Ollama' });
  await ollama.getByRole('radio', { name: 'small' }).check();
  await check(page, `${ui}-model-window`);
  await dialog(page).getByRole('button', { name: 'Use this model' }).click();
  await expect(button).toContainText('Ollama · small');

  model.reply = 'Second answer';
  await page.getByLabel('Your question').fill('And now?');
  await page.getByRole('button', { name: 'Send' }).click();
  await expect(line.last()).toHaveText('small · 1,210 tokens · Free');
  expect(JSON.parse(model.requests.at(-1)!).model).toBe('small');
  await check(page, `${ui}-model-chat`);

  // Kept for the project, and the answers still say who gave them.
  await page.reload();
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await expect(button).toContainText('Ollama · small');
  await page.getByRole('button', { name: 'Earlier conversations' }).click();
  await page.getByRole('list', { name: 'Earlier conversations' }).getByRole('button', { name: /^Why/ }).click();
  await expect(line).toHaveText([/^large/, /^small/]);

  await button.click();
  await dialog(page)
    .getByRole('radio', { name: /The usual model/ })
    .check();
  await dialog(page).getByRole('button', { name: 'Use this model' }).click();
  await expect(button).toContainText('large');
});

test('keeps several keys apart, with a name and credit for each', async ({ page, world, model, ui }) => {
  await start(page, world);
  model.dollars = '0.00';
  await call(page, 'PUT', '/providers/deepseek', { base_url: model.url, model: 'large', key: 'first-test-key' });
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), default_provider: 'deepseek' });
  await page.reload();
  await page.getByRole('button', { name: 'Settings' }).first().click();
  const openKeys = async () => {
    await page.getByRole('tab', { name: 'AI services' }).click();
    await page.getByRole('button', { name: 'Set up DeepSeek' }).click();
  };
  await openKeys();
  const keys = page.getByRole('list', { name: 'Keys', exact: true });
  // With only one there is nothing to choose, and the form asks for no other.
  await expect(keys.getByText('Default key')).toBeVisible();
  await expect(keys.getByRole('radio')).toHaveCount(0);
  await expect(page.getByLabel('API key', { exact: true })).toHaveCount(0);

  await page.getByRole('button', { name: 'Add key' }).click();
  const top = dialog(page);
  await expect(top.getByRole('button', { name: 'Save' })).toBeDisabled();
  await top.getByLabel('Name').fill('Work');
  await top.getByLabel('API key').fill('second-test-key');
  await check(page, `${ui}-key-window`);
  await top.getByRole('button', { name: 'Save' }).click();
  await expect(keys.getByRole('radio', { name: /Default key/ })).toBeChecked();
  await keys.getByRole('radio', { name: /Work/ }).check();
  await expect(page.getByText('Now using “Work”')).toBeVisible();
  await expect(keys.getByRole('radio', { name: /Work/ })).toBeChecked();
  await keys.getByRole('button', { name: 'Change “Default key”' }).click();
  await dialog(page).getByLabel('Name').fill('A private account with a rather long name');
  await dialog(page).getByRole('button', { name: 'Save' }).click();
  await expect(keys).toContainText('A private account with a rather long nam');
  await check(page, `${ui}-keys`);
  await page.setViewportSize({ width: 320, height: 860 });
  await check(page, `${ui}-keys-phone`);
  await page.setViewportSize({ width: 1360, height: 860 });
  expect(await page.content()).not.toContain('second-test-key');

  // Every key has its own credit, and every currency.
  await dialog(page).getByRole('button', { name: 'Close' }).click();
  await page.getByRole('tab', { name: 'Usage' }).click();
  const list = page.getByRole('list', { name: 'Credit' });
  await expect(list.getByRole('listitem')).toHaveCount(4);
  const dollars = list.getByRole('listitem').filter({ hasText: 'Work' }).filter({ hasText: 'USD' });
  await expect(dollars).toContainText('Nothing was ever paid in with this currency.');
  await expect(dollars).not.toContainText('Used up');
  await dollars.getByRole('button', { name: 'Change the credit of DeepSeek · Work USD' }).click();
  await expect(dialog(page).getByLabel('Start (USD)')).toBeVisible();
  await page.keyboard.press('Escape');
  await check(page, `${ui}-quota-keys`);

  // Deleting asks first, and the next key takes over.
  await openKeys();
  await keys.getByRole('button', { name: 'Delete “Work”' }).click();
  await page.getByRole('button', { name: 'Forget key' }).last().click();
  await expect(keys.getByRole('listitem')).toHaveCount(1);
  await expect(keys.getByRole('radio')).toHaveCount(0);
});

test('warns before the credit is gone', async ({ page, world, model, ui }) => {
  await start(page, world);
  // Two providers: one tells what is left, the other does not.
  await call(page, 'PUT', '/providers/deepseek', { base_url: model.url, model: 'large', key: 'test-only' });
  await call(page, 'PUT', '/providers/anthropic', { base_url: '', model: '', key: 'test-only' });
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, default_provider: 'deepseek' });
  await page.reload();
  await openUsage(page);
  const list = page.getByRole('list', { name: 'Credit' });
  const row = (name: string) => list.getByRole('listitem').filter({ hasText: name });
  await expect(row('DeepSeek')).toContainText('of ¥50.00 · warns at ¥10.00');
  await expect(row('DeepSeek').getByRole('meter')).toHaveAttribute('aria-valuenow', '100');
  await expect(row('Claude')).toContainText('This provider does not tell what is left');

  await row('Claude').getByRole('button', { name: 'Set credit' }).click();
  const save = dialog(page).getByRole('button', { name: 'Save' });
  await expect(save).toBeDisabled();
  await dialog(page).getByLabel('Start (USD)').fill('20');
  await expect(dialog(page).getByLabel('Warn at (USD)')).toHaveAttribute('placeholder', '4');
  await dialog(page).getByLabel('Warn at (USD)').fill('2,5');
  await check(page, `${ui}-quota-window`);
  await save.click();
  await expect(row('Claude')).toContainText('of $20.00 · warns at $2.50');
  await check(page, `${ui}-quota`);
  await page.keyboard.press('Escape');

  // An answer costs something, and now little is left.
  model.balance = '8.40';
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await page.getByLabel('Your question').fill('Why?');
  await page.getByRole('button', { name: 'Send' }).click();
  await expect(page.getByText('Your credit with DeepSeek is almost used up: ¥8.40 left.')).toBeVisible();
  await expect(page.locator('.model-button')).toContainText('only ¥8.40 left');
  await check(page, `${ui}-quota-low`);
  await page.getByRole('button', { name: 'Show credit' }).click();
  await expect(row('DeepSeek')).toContainText('Almost used up');
  // Green, yellow and red say how much is left. A fifth or less is red.
  const bar = (name: string) => row(name).getByRole('meter').locator('> span');
  expect(await colourOf(bar('Claude'))).toBe('green');
  expect(await colourOf(bar('DeepSeek'))).toBe('red');
  await page.emulateMedia({ colorScheme: 'dark' });
  await check(page, `${ui}-quota-low-settings`);

  // Said once a day, not every time the window opens.
  await page.keyboard.press('Escape');
  const asked = page.waitForResponse((response) => response.url().includes('/quotas'));
  await page.reload();
  await asked;
  await page.waitForTimeout(300);
  await expect(page.getByText('is almost used up')).toHaveCount(0);

  // Paying in is a new beginning.
  model.balance = '100.00';
  await openUsage(page);
  await page.getByRole('button', { name: 'Ask again' }).click();
  await expect(row('DeepSeek')).toContainText('of ¥100.00 · warns at ¥20.00');
});
