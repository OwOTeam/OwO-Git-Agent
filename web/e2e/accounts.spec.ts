import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { CALM, limits, WEEKLY, type Limit } from './limits';
import { openUsage } from './spent';
import { call, expect, open, speak, test, type World } from './world';

const SCOPES = ['Gemini Models', 'Claude and GPT models'];
const GROUPS: Limit[] = SCOPES.flatMap((scope) => [
  { ...CALM, scope },
  { ...WEEKLY, scope },
]);
const EMPTY: Limit = { ...CALM, read: [[30, 80], [1, 96]] };

function noPrograms(world: World) {
  for (const name of ['CLAUDE', 'CODEX', 'ANTIGRAVITY']) world.env[`OWO_GIT_AGENT_${name}`] = join(world.folder, `no-${name}`);
}

async function begin(page: Page, world: World) {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
}

test('several subscriptions are folders, and each says what is left before it is opened', async ({ page, world, ui }) => {
  noPrograms(world);
  limits(world, { claude: [EMPTY, WEEKLY], codex: [CALM, WEEKLY], antigravity: GROUPS });
  await begin(page, world);
  await openUsage(page);
  const list = page.getByRole('list', { name: 'Subscriptions' });
  const head = (name: string) => list.getByRole('button', { name: new RegExp(`^${name}`), expanded: undefined }).and(page.locator('[aria-expanded]'));
  await expect(list.locator('[aria-expanded]')).toHaveCount(3);
  await expect(list.locator('.account-mark')).toHaveCount(3);
  await expect(list.getByRole('meter')).toHaveCount(0);
  await expect(head('Claude Code')).toContainText('5 hours: 4% left');
  await expect(head('Claude Code')).toContainText('Almost used up');
  await expect(head('Antigravity')).toContainText('Claude and GPT models · 5 hours: 64% left');
  await check(page, `${ui}-accounts-shut`);

  await head('Antigravity').press('Enter');
  await expect(head('Antigravity')).toHaveAttribute('aria-expanded', 'true');
  const inside = list.getByRole('list', { name: 'Antigravity' });
  await expect(inside.getByRole('meter')).toHaveCount(4);
  await expect(inside).toContainText('warns at');
  await expect(inside.locator('.quota-bar__kept')).toHaveCount(0);
  // The rows say it now, so the line above them does not repeat it.
  await expect(head('Antigravity')).not.toContainText('64%');
  await check(page, `${ui}-accounts-open`);

  // It is still open the next time, and the others are not.
  await page.reload();
  await openUsage(page);
  await expect(inside.getByRole('meter')).toHaveCount(4);
  await expect(list.getByRole('meter')).toHaveCount(4);
  await list.getByRole('button', { name: 'Set up · Codex' }).click();
  await expect(page.getByRole('dialog').last()).toContainText('Codex');
  await page.keyboard.press('Escape');
  await head('Antigravity').click();
  await expect(list.getByRole('meter')).toHaveCount(0);
});

test('one subscription needs no folder', async ({ page, world }) => {
  noPrograms(world);
  limits(world, { claude: [CALM, WEEKLY] });
  await begin(page, world);
  await openUsage(page);
  const list = page.getByRole('list', { name: 'Subscriptions' });
  await expect(list.getByRole('meter')).toHaveCount(2);
  const five = list.getByRole('meter').first();
  await expect(five).toHaveAttribute('aria-valuenow', '64');
  await expect(five.locator('.quota-bar__left')).toHaveAttribute('width', '64%');
  await expect(list.getByRole('listitem').first()).toContainText('36% used');
  await expect(list.getByRole('listitem').first()).toContainText('10% reserved');
  await expect(five.locator('.quota-bar__kept')).toHaveAttribute('width', '10%');
  await expect(list.getByRole('meter').last().locator('.quota-bar__kept')).toHaveAttribute('width', '5%');
  await expect(list.locator('[aria-expanded]')).toHaveCount(0);
});

test('keys of one provider are a folder beside another provider', async ({ page, world, model, ui }) => {
  await begin(page, world);
  await call(page, 'PUT', '/providers/deepseek', { base_url: model.url, model: 'large', key: 'test-only' });
  await call(page, 'POST', '/providers/deepseek/keys', { alias: 'Work', key: 'another-test-key' });
  await call(page, 'PUT', '/providers/anthropic', { base_url: '', model: '', key: 'test-only' });
  await page.reload();
  await openUsage(page);
  const list = page.getByRole('list', { name: 'Credit', exact: true });
  const deepseek = list.locator('[aria-expanded]');
  await expect(deepseek).toHaveCount(1);
  await expect(deepseek).toContainText('Default key');
  await expect(deepseek).toContainText('Work');
  await expect(list.locator('.account-mark')).toHaveText(['CA', 'DS']);
  await check(page, `${ui}-accounts-keys-shut`);
  await deepseek.click();
  await expect(list.getByRole('list', { name: 'DeepSeek' }).getByRole('listitem').filter({ hasText: 'Work' }).first()).toBeVisible();
  await check(page, `${ui}-accounts-keys-open`);
});

for (const [language, scheme, width, title, name] of [
  ['zh-CN', 'dark', 1360, '订阅额度', 'Antigravity'],
  ['de', 'light', 860, 'Abos', 'Claude Code'],
] as const) {
  test(`the folders of the accounts fit: ${language} ${scheme} ${width}`, async ({ page, world, ui }) => {
    noPrograms(world);
    limits(world, { claude: [EMPTY, WEEKLY], codex: [CALM, WEEKLY], antigravity: GROUPS });
    await page.emulateMedia({ colorScheme: scheme });
    await begin(page, world);
    await speak(page, language);
    await page.getByRole('button', { name: language === 'de' ? 'Einstellungen' : '设置', exact: true }).first().click();
    await page.getByRole('tab', { name: language === 'de' ? 'Nutzung' : '用量' }).click();
    // Not before: in a narrow window, one of the interfaces keeps that button in a drawer.
    await page.setViewportSize({ width, height: 900 });
    const list = page.getByRole('list', { name: title });
    await list.locator('[aria-expanded]').filter({ hasText: name }).click();
    await expect(list.getByRole('meter').first()).toBeVisible();
    await check(page, `${ui}-accounts-${language}-${scheme}-${width}`);
  });
}
