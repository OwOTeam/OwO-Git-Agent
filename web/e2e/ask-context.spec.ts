import type { Page } from '@playwright/test';
import { check } from './checks';
import { call, expect, open, test, type Model, type World } from './world';

const meter = (page: Page) => page.getByRole('button', { name: /^Context usage:/ });
const details = (page: Page) => page.getByRole('dialog', { name: 'Context usage' });
const history = (page: Page) => page.getByRole('button', { name: 'Earlier conversations' });
const newChat = (page: Page) => page.getByRole('button', { name: 'New conversation', exact: true });
const question = (page: Page) => page.getByLabel('Your question');

async function showAssistant(page: Page) {
  await page.getByRole('button', { name: 'Ask AI', exact: true }).click();
}

async function start(page: Page, world: World, model: Model) {
  const repo = world.repo('shop');
  repo.write('menu.txt', 'soup\n');
  repo.commit('feat: a menu');
  await open(page, world, [repo]);
  await call(page, 'PUT', '/providers/ollama', { base_url: model.url, model: 'large', key: null });
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, default_provider: 'ollama' });
  await page.reload();
  await showAssistant(page);
  model.usage.prompt_tokens = 31_990;
  model.reply = 'The menu has soup.';
}

async function ask(page: Page, text = 'What is on the menu?') {
  await question(page).fill(text);
  await question(page).press('Enter');
  await expect(page.locator('.answer').last()).toHaveText('The menu has soup.');
  await expect(page.getByRole('button', { name: 'Send', exact: true })).toBeVisible();
}

test('the first answer has a meter with details that can be hovered and kept open', async ({ page, world, model, ui }) => {
  model.contexts.large = 200_000;
  await start(page, world, model);
  await expect(meter(page)).toHaveCount(0);
  expect(model.contextReads).toBe(0);
  const modelButton = page.getByRole('button', { name: /^Model that/ });
  const modelX = (await modelButton.boundingBox())!.x;
  await ask(page);
  await expect(meter(page)).toHaveText('16%');
  await expect(meter(page).locator('.context-meter__bar')).toHaveCount(1);
  expect((await modelButton.boundingBox())!.x).toBeCloseTo(modelX);
  await meter(page).hover();
  await expect(details(page)).toContainText('32K / 200K · 16%');
  await expect(details(page)).toContainText('Limit from the provider');
  await details(page).getByLabel('Custom limit').hover();
  await check(page, `${ui}-ask-context-hover`);
  await expect(details(page)).toBeVisible();
  await meter(page).click();
  await page.mouse.move(1, 1);
  await check(page, `${ui}-ask-context-open`);
  await expect(details(page)).toBeVisible();
  await meter(page).click();
  await expect(details(page)).toHaveCount(0);
});

test('an unknown limit has only the count and can be set and cleared with the keyboard', async ({ page, world, model, ui }) => {
  await page.setViewportSize({ width: 860, height: 860 });
  await page.emulateMedia({ colorScheme: 'dark' });
  await start(page, world, model);
  await ask(page);
  await expect(meter(page)).toHaveText('32K');
  await expect(meter(page).locator('.context-meter__bar')).toHaveCount(0);

  await meter(page).focus();
  await page.keyboard.press('Enter');
  await expect(details(page)).toContainText('Limit unknown');
  await page.keyboard.press('Tab');
  const field = details(page).getByLabel('Custom limit');
  await expect(field).toBeFocused();
  await field.fill('400000');
  await page.keyboard.press('Enter');
  await expect(meter(page)).toHaveText('8%');
  await expect(details(page)).not.toContainText('Limit unknown');
  await check(page, `${ui}-ask-context-custom`);
  const clear = details(page).getByRole('button', { name: 'Clear custom limit' });
  await clear.focus();
  await page.keyboard.press('Enter');
  await expect(meter(page)).toHaveText('32K');
  await expect(field).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(details(page)).toHaveCount(0);
  await expect(meter(page)).toBeFocused();
  expect(model.requests).toHaveLength(1);
});

test('the warning gets stronger after a local limit changes and can start a new conversation', async ({ page, world, model, ui }) => {
  model.contexts.large = 40_000;
  await start(page, world, model);
  await ask(page);
  const warning = page.locator('.context-warning');
  await expect(warning).toHaveAttribute('data-tone', 'warning');
  await expect(warning).toContainText('Nearly full');
  await expect(meter(page)).toHaveText('80%');

  model.contexts.large = 33_000;
  await ask(page, 'What else is there?');
  await expect(warning).toHaveAttribute('data-tone', 'problem');
  await expect(meter(page)).toHaveText('97%');
  await question(page).fill('My follow-up draft');
  await check(page, `${ui}-ask-context-nearly-full`);
  await warning.getByRole('button', { name: 'Start a new conversation' }).click();
  await expect(meter(page)).toHaveCount(0);
  await expect(question(page)).toHaveValue('');
  await history(page).click();
  await page.getByRole('button', { name: /^What is on the menu/ }).click();
  await expect(question(page)).toHaveValue('My follow-up draft');
});

test('one new model limit is used for the old readings and the history after reload', async ({ page, world, model, ui }) => {
  model.contexts = { large: 200_000, small: 400_000 };
  await start(page, world, model);
  await ask(page);
  await newChat(page).click();
  await ask(page, 'What can I order?');
  await expect(meter(page)).toHaveText('16%');

  await page.getByRole('button', { name: /^Model that/ }).click();
  const picker = page.getByRole('dialog').last();
  await picker.locator('select').selectOption('ollama');
  await picker.getByRole('combobox', { name: 'Model', exact: true }).fill('small');
  await picker.getByRole('button', { name: 'Use this model' }).click();
  await expect(meter(page)).toHaveText('8%');
  await meter(page).click();
  await expect(details(page)).toContainText('32K / 400K · 8%');
  await expect(details(page)).toContainText('Measured with Ollama · large');
  await page.keyboard.press('Escape');

  await page.reload();
  await showAssistant(page);
  const reads = model.contextReads;
  await history(page).click();
  const rows = page.getByRole('list', { name: 'Earlier conversations' }).getByRole('listitem');
  await expect(rows).toHaveCount(2);
  await expect(rows.filter({ hasText: '32K · 8%' })).toHaveCount(2);
  expect(model.contextReads - reads).toBe(1);
  await check(page, `${ui}-ask-context-history`);
  await rows.getByRole('button', { name: /^What can I order/ }).click();
  await expect(meter(page)).toHaveText('8%');
});
