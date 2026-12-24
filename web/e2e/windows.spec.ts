import type { Locator, Page } from '@playwright/test';
import { check } from './checks';
import { expect, open, test, type World } from './world';

// The windows about ignored files, secrets and previews, for people who need
// large text or cannot use a mouse.

/** Put together here, so that no other scanner stops at this file. */
const TOKEN = `ghp_${'q7Rt2mZx9KpLw4VbN8sYc3HdF6gJ5TkP1aQe'}`;
const PASSWORD = ['kept', 'by', 'ann', '1984'].join('-');

function shop(world: World) {
  const repo = world.repo('shop');
  repo.write('.gitignore', 'dist/\n*.log\n');
  repo.write('src/upload.py', `KEY = '${TOKEN}'\n`);
  repo.commit('feat: upload');
  repo.git('switch', '-q', '-c', 'topic');
  repo.write('page.txt', '1\n');
  repo.commit('feat: page');
  repo.write('config.yaml', `database:\n  password: ${PASSWORD}\n`);
  repo.git('add', 'config.yaml');
  return repo;
}

const dialog = (page: Page) => page.getByRole('dialog').last();
const project = (page: Page) => page.getByRole('button', { name: /^shop/ }).first();

/** Goes on with one key until something has the focus, as people do it. */
async function reach(page: Page, key: 'Tab' | 'ArrowDown', target: Locator) {
  await expect(target).toBeVisible();
  for (let steps = 0; steps < 80; steps++) {
    if (await target.evaluate((element) => element === document.activeElement)) return;
    await page.keyboard.press(key);
  }
  throw new Error(`${target} cannot be reached with ${key}`);
}

async function choose(page: Page, name: string) {
  await project(page).focus();
  await page.keyboard.press('Shift+F10');
  await reach(page, 'ArrowDown', page.getByRole('menuitem', { name }));
  await page.keyboard.press('Enter');
}

test('the windows stay usable with text twice as large', async ({ page, world, ui }) => {
  await page.setViewportSize({ width: 1360, height: 860 });
  await page.addInitScript(() => {
    addEventListener('DOMContentLoaded', () => {
      document.documentElement.style.fontSize = '200%';
    });
  });
  await open(page, world, [shop(world)]);
  await page.reload();
  expect(await page.evaluate(() => getComputedStyle(document.body).fontSize)).toMatch(/^(28|30)px$/);

  await choose(page, 'Rules for ignored files');
  await expect(dialog(page).getByRole('list', { name: 'Rules for ignored files' })).toBeVisible();
  await check(page, `windows-large-rules-${ui}`);
  await page.keyboard.press('Escape');

  await choose(page, 'Secrets in the history');
  await expect(dialog(page)).toContainText('GitHub key', { timeout: 30_000 });
  await check(page, `windows-large-leaks-${ui}`);
  await page.keyboard.press('Escape');

  await page.getByLabel('Commit message').fill('feat: settings');
  await page.getByRole('button', { name: 'Commit 1 file' }).click();
  await expect(dialog(page)).toContainText('There may be secrets in this commit');
  await check(page, `windows-large-secrets-${ui}`);
});

test('a key in the history and a commit with a password, without a mouse', async ({ page, world }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  await choose(page, 'Secrets in the history');
  const answer = dialog(page).getByRole('button', { name: 'Not a secret' }).first();
  await expect(answer).toBeVisible({ timeout: 30_000 });
  await reach(page, 'Tab', answer);
  await page.keyboard.press('Enter');
  await expect(dialog(page).getByText('Dealt with (1)')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await page.getByLabel('Commit message').focus();
  await page.keyboard.type('feat: settings');
  await reach(page, 'Tab', page.getByRole('button', { name: 'Commit 1 file' }));
  await page.keyboard.press('Enter');
  await expect(dialog(page)).toContainText('There may be secrets in this commit');
  await reach(page, 'Tab', dialog(page).getByRole('checkbox', { name: /want to commit anyway/ }));
  await page.keyboard.press('Space');
  await reach(page, 'Tab', dialog(page).getByRole('button', { name: 'Commit', exact: true }));
  await page.keyboard.press('Enter');
  await expect.poll(() => repo.git('log', '-1', '--format=%s')).toBe('feat: settings');
});
