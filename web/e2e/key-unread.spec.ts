import type { Page } from '@playwright/test';
import { check } from './checks';
import { call, expect, open, test } from './world';

/** Nobody can ever own such an address, so nothing is sent anywhere. */
const CLOUD = 'https://cloud.invalid/v1';
const UNREAD = 'The key cannot be read right now. Try again.';

/** The service of a test has no keyring, so its answer is changed on the way. */
async function silence(page: Page, path: string, change: (item: Record<string, unknown>) => void) {
  const state = { silent: true };
  await page.route(`**/api/v1/${path}`, async (route) => {
    if (!state.silent || route.request().method() !== 'GET') return route.fallback();
    const response = await route.fetch();
    const all = await response.json();
    all.forEach(change);
    await route.fulfill({ response, json: all });
  });
  return state;
}

test('a key that cannot be read right now is not called missing, and can be read again', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  await call(page, 'PUT', '/providers/deepseek', { base_url: CLOUD, model: 'large', key: 'test-only' });
  const keyring = await silence(page, 'providers', (item) => {
    if (item.id === 'deepseek') Object.assign(item, { key_place: null, key_unread: true, ready: false, keys: [] });
  });
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('tab', { name: 'AI services' }).click();
  const row = page.getByRole('list', { name: 'API keys' }).getByRole('listitem').filter({ hasText: 'DeepSeek' });
  await expect(row).toContainText(UNREAD);
  await check(page, `${ui}-key-unread-row`);

  await row.getByRole('button', { name: 'Set up DeepSeek' }).click();
  const window = page.getByRole('dialog').last();
  await expect(window.getByRole('alert')).toContainText(UNREAD);
  await expect(window).not.toContainText('Enter an API key first.');
  await check(page, `${ui}-key-unread-window`);

  // The keyring is back.
  keyring.silent = false;
  await window.getByRole('button', { name: 'Try again' }).click();
  await expect(window.getByRole('alert')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(row).toContainText('large');
  await expect(row).not.toContainText(UNREAD);
  await expect(row.getByRole('button', { name: 'Try again' })).toHaveCount(0);
});

test('the list of MCP servers says whose key cannot be read right now', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  const server = { name: 'Weather', reach: { kind: 'address', url: 'https://cloud.invalid/mcp' }, on: false, allowed: [], secret: 'test-only' };
  await call(page, 'POST', '/mcp-servers', server);
  const keyring = await silence(page, 'mcp-servers', (item) => Object.assign(item, { has_secret: false, secret_unread: true }));
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('tab', { name: 'MCP' }).click();
  const row = page.getByRole('listitem').filter({ hasText: 'Weather' });
  await expect(row).toContainText(UNREAD);
  await check(page, `${ui}-key-unread-mcp`);
  keyring.silent = false;
  await row.getByRole('button', { name: 'Try again' }).click();
  await expect(row).not.toContainText(UNREAD);
});
