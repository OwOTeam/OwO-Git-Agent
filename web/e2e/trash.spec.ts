import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { talk } from './talks';
import { expect, open, openView, speak, test, type World } from './world';

const day = '2026-12-02';

/** Two conversations worth a card, and four that came to nothing. */
function shop(world: World) {
  const repo = world.repo('shop');
  const reply = 'Sorted by the last login. The column can be clicked, too.';
  const files = {
    limit: talk(world, repo, 'limit', { request: 'Add paging to the list of orders', refused: 'rate_limit', day, rested: true }),
    login: talk(world, repo, 'login', { request: 'Export the orders as a spreadsheet', refused: 'authentication_failed', day, rested: true }),
    old: talk(world, repo, 'old', { title: 'User list', request: 'Sort the user list', reply, day, rested: true }),
    fresh: talk(world, repo, 'fresh', { request: 'Print labels for the parcels', day }),
  };
  talk(world, repo, 'new', { title: 'User list by login', request: 'Sort the user list by the last login', reply });
  talk(world, repo, 'sign-in', { title: '[WIP] Single sign-on', request: 'Let customers sign in with their own accounts' });
  // What Claude Code keeps next to a conversation.
  const result = join(dirname(files.limit), 'limit/tool-results/1.txt');
  mkdirSync(dirname(result), { recursive: true });
  writeFileSync(result, 'x'.repeat(4000));
  return { repo, files, result };
}

const titles = (page: Page) => page.locator('.card-open');
const trash = (page: Page) => page.getByRole('dialog', { name: 'Trash' });
const row = (page: Page, text: string) => trash(page).getByRole('listitem').filter({ hasText: text });

test('conversations that came to nothing wait in the trash until the user deletes them', async ({ page, world, ui }) => {
  const { repo, files, result } = shop(world);
  await open(page, world, [repo]);
  await openView(page, 'Board');
  await expect(titles(page)).toHaveText(['Single sign-on', 'User list by login'], { useInnerText: true });

  // The search says that there is more, and shows only that.
  await page.getByRole('combobox', { name: 'Find cards' }).fill('orders');
  await page.getByRole('button', { name: '2 more in the trash' }).click();
  await expect(trash(page).getByRole('listitem')).toHaveCount(2);
  await page.keyboard.press('Escape');
  await expect(trash(page)).toBeHidden();
  await page.getByRole('button', { name: 'Clear the search' }).first().click();

  await page.getByRole('button', { name: 'Trash 4' }).click();
  await expect(row(page, 'Add paging')).toContainText('The usage limit was reached, no answer');
  await expect(row(page, 'Export the orders')).toContainText('Not signed in, no answer');
  await expect(row(page, 'Sort the user list')).toContainText('everything is in “User list by login”');
  await expect(trash(page).getByRole('button', { name: 'Delete for good…' })).toBeDisabled();

  // Back on the board, and it stays there after the next reading.
  await row(page, 'Export the orders').getByRole('checkbox').check();
  await trash(page).getByRole('button', { name: 'Put back on the board' }).click();
  await expect(trash(page).getByRole('listitem')).toHaveCount(3);
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Read again' }).click();
  await expect(titles(page).filter({ hasText: 'Export the orders' })).toBeVisible();
  await page.getByRole('button', { name: 'Trash 3' }).click();

  // What goes and what stays is said first. Cancel is the easy way out.
  await trash(page).getByRole('checkbox', { name: 'Select all (3)' }).check();
  const question = page.getByRole('dialog', { name: 'Delete 2 conversations for good?' });
  await trash(page).getByRole('button', { name: 'Delete for good…' }).click();
  await expect(question).toContainText('This cannot be undone.');
  await expect(question.getByRole('list', { name: 'Still open, or active within the last hour' })).toHaveText('Print labels for the parcels');
  await expect(question.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await check(page, `${ui}-trash-question`);
  await page.keyboard.press('Enter');
  await expect(question).toBeHidden();
  expect(existsSync(files.limit)).toBe(true);

  await trash(page).getByRole('button', { name: 'Delete for good…' }).click();
  await question.getByRole('button', { name: 'Delete for good' }).click();
  await expect(page.getByText(/^2 conversations deleted, .* freed$/)).toBeVisible();
  await expect(trash(page).getByRole('listitem')).toHaveCount(1);
  expect([files.limit, files.old, dirname(result)].map((path) => existsSync(path))).toEqual([false, false, false]);
  expect([files.fresh, files.login].map((path) => existsSync(path))).toEqual([true, true]);
});

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360, tab: 'Board', name: 'Trash', remove: 'Delete for good…' },
  { language: 'zh-CN', scheme: 'dark', width: 860, tab: '看板', name: '垃圾桶', remove: '永久删除…' },
  { language: 'de', scheme: 'light', width: 320, tab: 'Board', name: 'Papierkorb', remove: 'Endgültig löschen …' },
  { language: 'zh-CN', scheme: 'dark', width: 320, tab: '看板', name: '垃圾桶', remove: '永久删除…' },
] as const;

for (const { language, scheme, width, tab, name, remove } of LOOKS) {
  test(`the trash looks right: ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const { repo } = shop(world);
    await open(page, world, [repo]);
    await speak(page, language);
    await page.setViewportSize({ width, height: 900 });
    await openView(page, tab);
    const button = page.getByRole('button', { name: `${name} 4` });
    await expect(button).toBeVisible();
    const shot = `${ui}-trash-${language}-${scheme}-${width}`;
    await check(page, `${shot}-1-board`);
    await button.click();
    await page.getByRole('dialog', { name }).getByRole('checkbox').first().check();
    await check(page, `${shot}-2-open`);
    await page.getByRole('dialog', { name }).getByRole('button', { name: remove }).click();
    await expect(page.getByRole('dialog')).toHaveCount(2);
    await check(page, `${shot}-3-question`);
  });
}
