import { appendFileSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check, colourOf, settled } from './checks';
import { onPhone } from './phones';
import { dayAgo, earlier, openUsage, start } from './spent';
import { call, expect, test, useModel, type World } from './world';

const dialog = (page: Page) => page.getByRole('dialog').last();

/** The button to send is a circle, however much is written, and what stands below begins where the words do. */
async function looksTidy(page: Page) {
  const field = page.getByLabel('Your question');
  const send = page.getByRole('button', { name: 'Send' });
  const model = page.getByRole('button', { name: /^Model that answers/ }).locator('svg');
  for (const text of ['One line', 'One\nafter\nthe\nother']) {
    await field.fill(text);
    const [words, circle, icon] = (await Promise.all([field, send, model].map((one) => one.boundingBox()))).map((box) => box!);
    expect(circle!.width).toBe(circle!.height);
    expect(Math.abs(words!.y + words!.height - circle!.y - circle!.height)).toBeLessThanOrEqual(3);
    expect(Math.abs(words!.x - icon!.x)).toBeLessThanOrEqual(1);
  }
  await check(page, 'glass-model-lines');
  await field.fill('');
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

test('shows what the models used and cost, and takes a price of one’s own', async ({ page, world, ui }) => {
  const id = await start(page, world);
  await openUsage(page);
  await expect(page.getByText('No AI was used in this period')).toBeVisible();
  await expect(page.locator('.heat')).toBeVisible();
  earlier(world, id);
  await page.getByRole('button', { name: 'Try again' }).click();

  const total = page.locator('.usage-total');
  await expect(total).toContainText('at least $0.95');
  await expect(total).toContainText('Requests39');
  const models = page.getByRole('list', { name: 'By model' });
  await expect(models.getByRole('listitem')).toHaveCount(3);
  await expect(models.getByRole('listitem').first()).toContainText('claude-sonnet-5-6');
  await expect(models.getByRole('listitem').first()).toContainText('$2 sent, $0.10 cached, $10 received');
  await expect(page.getByRole('list', { name: 'By project' })).toContainText('Not about a project');
  await check(page, `${ui}-usage`);

  // A price that is entered later counts for what had none.
  const house = models.getByRole('listitem').filter({ hasText: 'house-model' });
  await expect(house).toContainText('Cost unknown');
  await house.getByRole('button', { name: 'Change the price of house-model' }).click();
  const save = dialog(page).getByRole('button', { name: 'Save price' });
  await expect(save).toBeDisabled();
  await dialog(page).getByLabel('Sent', { exact: true }).fill('1,5');
  await dialog(page).getByLabel('Received').fill('6');
  await check(page, `${ui}-usage-price`);
  await save.click();
  await expect(house).toContainText('Your price');
  await expect(house).not.toContainText('Cost unknown');
  await expect(total).not.toContainText('at least');

  // The range controls the total and its outline, not which days can be inspected.
  const source = page.getByRole('group', { name: 'Source' });
  const period = page.getByRole('group', { name: 'Period', exact: true });
  const unit = page.getByRole('group', { name: 'What is counted' });
  const heat = page.locator('.heat');
  await expect(page.getByRole('heading', { name: /Usage per day · Past year/ })).toBeVisible();
  await expect(heat.locator('.heat__scale')).toContainText('Cost (USD)');
  await expect(heat.locator('[data-range]')).toHaveCount(30);
  await settled(page);
  const [scope, span, figures, measure] = await Promise.all([source, period, total, unit].map((item) => item.boundingBox()));
  expect(scope!.y).toBeLessThan(span!.y);
  expect(span!.y).toBeLessThan(figures!.y);
  expect(figures!.y).toBeLessThan(measure!.y);
  expect(measure!.width).toBeLessThan(scope!.width / 2);
  await period.getByRole('button', { name: '7 days' }).click();
  await expect(total).toContainText('Requests14');
  await expect(heat.locator('[data-range]')).toHaveCount(7);
  await expect(heat.locator('.heat__area .heat__slot:not([data-level="0"])')).toHaveCount(24);
  await heat.locator(`[data-day="${dayAgo(19)}"]`).click();
  await page.mouse.move(0, 0);
  await expect(page.locator('.usage-day')).toContainText('This day is outside the total');
  await expect(period.getByRole('button', { name: '7 days' })).toHaveAttribute('aria-pressed', 'true');
  await check(page, `${ui}-usage-outside`);
  await period.getByRole('button', { name: '30 days' }).click();
  await expect(page.locator('.usage-day')).toHaveCount(0);
  await expect(total).toContainText('Requests39');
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
  await expect(page.getByRole('list', { name: 'Local models' })).toContainText('qwen3:8b');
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
  await expect(total).toBeInViewport();
  await expect(page.getByRole('button', { name: '30 days', exact: true })).toBeFocused();
});

test('the calendar shows agents by their tokens', async ({ page, world, ui }) => {
  const id = await start(page, world);
  earlier(world, id);
  credit(world);
  await page.reload();
  await openUsage(page);
  await page.getByRole('group', { name: 'Source' }).getByRole('button', { name: 'Tasks from here' }).click();
  const calendar = page.getByRole('application', { name: /^Tokens per day/ });
  await expect(calendar.locator('.heat__slot:not([data-level="0"])')).toHaveCount(1);
  const total = page.locator('.usage-total');
  await expect(total).toContainText('Requests2');
  await expect(total).toContainText('Cost unknown');
  await expect(page.locator('.heat__scale')).toContainText('Tokens');
  const used = calendar.locator(`[data-day="${dayAgo(2)}"]`);
  await used.hover();
  await expect(page.locator('.heat__tip')).toContainText('Cost unknown');
  await used.click();
  const agents = page.getByRole('list', { name: 'By agent' });
  await expect(agents.getByRole('listitem')).toHaveCount(2);
  await expect(agents.getByRole('listitem').first()).toContainText('Claude Code');
  // Written by an earlier version, which did not ask how they are paid.
  await expect(agents.getByText('Payment unknown')).toHaveCount(2);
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
  // Two lists that open, and not one long one with everything.
  const provider = dialog(page).getByLabel('Provider');
  const name = dialog(page).getByRole('combobox', { name: 'Model' });
  await expect(provider.locator('option:checked')).toHaveText(/^Default provider /);
  await expect(name).toHaveValue('The usual model: large');
  await name.click();
  const options = page.getByRole('listbox').getByRole('option');
  await expect(options.first()).toHaveText('The usual model: large');
  await options.filter({ hasText: /^small$/ }).click();
  await expect(dialog(page)).toContainText('Only for shop');
  await name.click();
  await options.first().click();
  await expect(name).toHaveValue('The usual model: large');
  await expect(dialog(page)).not.toContainText('Only for shop');
  await provider.selectOption({ label: 'Ollama' });
  await expect(name).toHaveValue('small');
  const use = dialog(page).getByRole('button', { name: 'Use this model' });
  await name.fill('sm');
  await expect(use).toBeDisabled();
  const proposed = page.getByRole('listbox').getByRole('option');
  await expect(proposed).toHaveText(['small']);
  await proposed.click();
  await expect(use).toBeEnabled();
  await check(page, `${ui}-model-window`);
  await dialog(page).getByRole('button', { name: 'Use this model' }).click();
  await expect(button).toContainText('Ollama · small');

  model.reply = 'Second answer';
  await page.getByLabel('Your question').fill('And now?');
  await page.getByRole('button', { name: 'Send' }).click();
  await expect(line.last()).toHaveText('small · 1,210 tokens · Free');
  expect(JSON.parse(model.requests.at(-1)!).model).toBe('small');
  await check(page, `${ui}-model-chat`);
  if (ui === 'glass') await looksTidy(page);

  // Kept for the project, and the answers still say who gave them.
  await page.reload();
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await expect(button).toContainText('Ollama · small');
  await page.getByRole('button', { name: 'Earlier conversations' }).click();
  await page.getByRole('list', { name: 'Earlier conversations' }).getByRole('button', { name: /^Why/ }).click();
  await expect(line).toHaveText([/^large/, /^small/]);

  await button.click();
  await expect(provider.locator('option:checked')).toHaveText('Ollama');
  await name.click();
  await expect(options.first()).toHaveText(/^The usual model: .* · large$/);
  await options.first().click();
  await expect(provider).toHaveValue('');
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
  await expect(keys.getByRole('button', { name: /^Use “/ })).toHaveCount(0);
  await expect(page.getByLabel('API key', { exact: true })).toHaveCount(0);

  await page.getByRole('button', { name: 'Add key' }).click();
  const top = dialog(page);
  await expect(top.getByRole('button', { name: 'Save' })).toBeDisabled();
  await top.getByLabel('Name').fill('Work');
  await top.getByLabel('API key').fill('second-test-key');
  await check(page, `${ui}-key-window`);
  await top.getByRole('button', { name: 'Save' }).click();
  const key = (name: string) => keys.getByRole('listitem').filter({ hasText: name });
  await expect(key('Default key')).toContainText('in use');
  // They stand first in the window, and one click changes to another one.
  const model_ = dialog(page).getByLabel('Model', { exact: true }).first();
  expect((await keys.boundingBox())!.y).toBeLessThan((await model_.boundingBox())!.y);
  await keys.getByRole('button', { name: 'Use “Work”' }).click();
  await expect(page.getByText('Now using “Work”')).toBeVisible();
  await expect(key('Work')).toContainText('in use');
  await expect(key('Default key').getByRole('button', { name: 'Use “Default key”' })).toBeVisible();
  await keys.getByRole('button', { name: 'Change “Default key”' }).click();
  await dialog(page).getByLabel('Name').fill('A private account with a rather long name');
  await dialog(page).getByRole('button', { name: 'Save' }).click();
  await expect(keys).toContainText('A private account with a rather long nam');
  await check(page, `${ui}-keys`);
  await onPhone(page, { width: 320, height: 860 }, () => check(page, `${ui}-keys-phone`));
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
  await expect(keys.getByRole('button', { name: /^Use “/ })).toHaveCount(0);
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
  const save = dialog(page).getByRole('button', { name: 'Save credit settings' });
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
  await expect(page.getByRole('region', { name: 'Show credit' })).toBeFocused();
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
  const refresh = page.locator('.card-title').getByRole('button', { name: 'Ask again' });
  await expect(refresh).toHaveText('');
  await refresh.click();
  await expect(row('DeepSeek')).toContainText('of ¥100.00 · warns at ¥20.00');
});
