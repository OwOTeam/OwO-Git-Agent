import type { Page } from '@playwright/test';
import { check } from './checks';
import { hosted, signedIn } from './hub';
import { test, type Outside } from './outside';
import { call, expect, open, type World } from './world';

/** Put together here, so that no other scanner stops at this file. */
const TOKEN = `ghp_${'q7Rt2mZx9KpLw4VbN8sYc3HdF6gJ5TkP1aQe'}`;
const OTHER = ['sk', 'live', 'h4Tz8Qw2Lm6Rx9Vb3Nc7Kd5P'].join('_');
const PASSWORD = ['kept', 'by', 'ann', '1984'].join('-');

/** A public project: one key is deleted but pushed, another one is only here. */
function shop(world: World, outside: Outside) {
  signedIn(world);
  outside.standings['ann/shop'] = { isPrivate: false, owner: { __typename: 'User', login: 'ann' } };
  outside.hub.details = {
    security_and_analysis: {
      secret_scanning: { status: 'enabled' },
      secret_scanning_push_protection: { status: 'disabled' },
    },
  };
  const bare = hosted(world, 'shop');
  const repo = world.repo('shop');
  repo.write('src/upload.py', `KEY = '${TOKEN}'\n`);
  repo.write('config.yaml', `database:\n  password: ${PASSWORD}\n`);
  repo.commit('feat: upload');
  repo.write('src/upload.py', "KEY = os.environ['KEY']\n");
  repo.commit('fix: no key in the code');
  repo.git('remote', 'add', 'origin', 'git@github.com:ann/shop.git');
  repo.git('push', '-q', bare.path, 'main');
  repo.git('fetch', '-q', bare.path, 'main:refs/remotes/origin/main');
  repo.git('branch', '-q', '--set-upstream-to=origin/main');
  repo.write('pay.py', `PAY = '${OTHER}'\n`);
  repo.commit('feat: pay');
  return repo;
}

const dialog = (page: Page) => page.getByRole('dialog').last();
const bar = (page: Page) => page.getByRole('alert').filter({ hasText: 'was pushed and has to be replaced' });
const part = (page: Page, name: string) =>
  dialog(page).locator('.leaks__group').filter({ has: page.getByRole('heading', { name, exact: true }) });
const close = (page: Page) => dialog(page).getByRole('button', { name: 'Close' }).first().click();

test('a pushed key stays in sight until it is replaced', async ({ page, world, outside, ui }) => {
  const repo = shop(world, outside);
  await open(page, world, [repo]);
  await expect(bar(page)).toBeVisible({ timeout: 30_000 });
  const mark = page.locator('.states__one--leaks');
  await expect(mark).toHaveText('1 secret to replace');
  await check(page, `leaks-bar-${ui}`);
  await bar(page).getByRole('button', { name: 'Show' }).click();

  const urgent = part(page, 'Replace these');
  await expect(urgent).toContainText('GitHub key');
  await expect(urgent).toContainText('Pushed to a public repository: anyone can read it');
  await expect(urgent).toContainText('Gone from the current version, still in the history');
  await expect(urgent).toContainText(/src\/upload\.py.*Line 1/);
  await expect(urgent.getByRole('link', { name: 'Replace it at GitHub' })).toHaveAttribute('href', 'https://github.com/settings/tokens');
  await expect(part(page, 'Not pushed yet')).toContainText('pay.py');
  await expect(part(page, 'Please check these')).toContainText('config.yaml');
  const guard = part(page, 'What GitHub checks itself');
  await expect(guard).toContainText(/in the repository.*On.*in a push.*Off/);
  await expect(guard.getByRole('link', { name: 'Turn it on at GitHub' })).toBeVisible();
  await expect(dialog(page)).toContainText('Checked');
  // Where it is, but never what it is.
  for (const secret of [TOKEN, OTHER, PASSWORD]) await expect(dialog(page)).not.toContainText(secret);
  await check(page, `leaks-${ui}`);

  await urgent.getByRole('button', { name: 'Remind me tomorrow' }).click();
  await expect(urgent).toContainText('Reminder tomorrow');
  await close(page);
  await expect(bar(page)).toHaveCount(0);
  await expect(mark).toHaveText('1 secret to replace');

  await page.locator('[data-tour=project]').click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Secrets in the history' }).click();
  await urgent.getByRole('button', { name: 'Mark as replaced' }).click();
  await expect(urgent).toHaveCount(0);
  await expect(mark).toHaveCount(0);
  // The one for the reminder may still be there.
  await page.getByRole('button', { name: 'Undo' }).last().click();
  await expect(urgent).toBeVisible();
  await urgent.getByRole('button', { name: 'Mark as replaced' }).click();
  await part(page, 'Please check these').getByRole('button', { name: 'Mark as not a secret' }).click();
  await dialog(page).getByText('Dealt with (2)').click();
  await expect(dialog(page).getByRole('button', { name: 'Put back on the list' })).toHaveCount(2);
  await check(page, `leaks-done-${ui}`);
});

test('the note for others says where and not what', async ({ page, world, outside, context }) => {
  const repo = shop(world, outside);
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await open(page, world, [repo]);
  await bar(page).getByRole('button', { name: 'Show' }).click({ timeout: 30_000 });
  await part(page, 'Replace these').getByRole('button', { name: 'Copy a note' }).click();
  await expect(page.getByText('Copied. The secret itself is not in it')).toBeVisible();
  const note = await page.evaluate(() => navigator.clipboard.readText());
  expect(note).toMatch(/^shop: GitHub key \(ghp_…\)\n/);
  expect(note).toContain('src/upload.py · Line 1');
  expect(note).toContain('1. Create a new one');
  expect(note).not.toContain(TOKEN.slice(4));
});

test('fits in every width, language and theme', async ({ page, world, outside, ui }) => {
  const repo = shop(world, outside);
  await open(page, world, [repo]);
  await expect(bar(page)).toBeVisible({ timeout: 30_000 });
  const settings = await call(page, 'GET', '/settings');
  const looks = [
    { language: 'zh-CN', theme: 'light', width: 1360 },
    { language: 'de', theme: 'dark', width: 320 },
    { language: 'zh-CN', theme: 'dark', width: 860 },
  ];
  for (const { language, theme, width } of looks) {
    await call(page, 'PUT', '/settings', { ...settings, language, theme });
    await page.setViewportSize({ width, height: 860 });
    await page.reload();
    await expect(page.locator('.leak-bar')).toBeVisible();
    await check(page, `leaks-bar-${ui}-${language}-${width}`);
    await page.locator('.leak-bar button').first().click();
    await expect(page.locator('.leaks__guard')).toBeVisible();
    await check(page, `leaks-${ui}-${language}-${width}`);
    await page.locator('.leaks__end').scrollIntoViewIfNeeded();
    await check(page, `leaks-end-${ui}-${language}-${width}`);
  }
});

test('says so if there is nothing, and what was not checked', async ({ page, world, ui }) => {
  const whole = world.repo('whole');
  whole.write('a.txt', '1\n');
  whole.commit('feat: one');
  whole.write('a.txt', '2\n');
  whole.commit('feat: two');
  whole.git('clone', '-q', '--depth=1', `file://${whole.path}`, '../part');
  const { path } = whole;
  const page1 = { path: path.replace(/whole$/, 'part') } as typeof whole;
  await open(page, world, [whole, page1]);
  const show = async (name: string) => {
    await page.locator('nav, aside').getByText(name, { exact: true }).first().click({ button: 'right' });
    await page.getByRole('menuitem', { name: 'Secrets in the history' }).click();
    await expect(dialog(page)).toContainText('No secrets found in the history');
  };
  await show('whole');
  await expect(dialog(page)).toContainText('All branches, tags and stashes were checked.');
  await check(page, `leaks-none-${ui}`);
  await close(page);
  await show('part');
  await expect(dialog(page)).toContainText('Older ones were not checked.');
  await expect(dialog(page)).not.toContainText('All branches, tags and stashes were checked.');

  await close(page);
  await page.getByRole('button', { name: 'Settings' }).first().click();
  const background = page.getByRole('switch', { name: 'Search in the background' });
  await background.scrollIntoViewIfNeeded();
  await check(page, `leaks-settings-${ui}`);
  await background.click();
  await expect.poll(async () => (await call(page, 'GET', '/settings')).check_history).toBe(false);
  await page.getByRole('button', { name: 'Check now' }).first().click();
  await expect(page.getByText('Findings will be marked in the list of projects')).toBeVisible();
});
