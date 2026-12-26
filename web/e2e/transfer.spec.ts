import type { Page } from '@playwright/test';
import { behind, commitLarge, MEGABYTE } from './slowly';
import { agree, expect, open, sync, test, type World } from './world';

const card = (page: Page) => page.getByRole('region', { name: 'How far it is' });
const message = (page: Page, words: string) => page.locator('.toast, .notice').filter({ hasText: words });

function shop(world: World, options: string, name = 'shop') {
  const repo = world.repo(name);
  repo.write('a.txt', 'one\n');
  repo.commit('feat: start');
  return { repo, ...behind(world, repo, options) };
}

test('a push is watched, made small and told at the end', async ({ page, world, ui }) => {
  const { repo, bare } = shop(world, '--rate 1000000');
  commitLarge(repo, 'video.bin', 6 * MEGABYTE);
  await open(page, world, [repo]);
  await sync(page, ui, 'Push');
  // Nothing goes on before the user has answered, so nobody asks how far it is.
  await expect(page.getByRole('dialog')).toBeVisible();
  let asked = 0;
  page.on('request', (request) => (asked += request.url().endsWith('/transfers') ? 1 : 0));
  await page.waitForTimeout(2_000);
  expect(asked).toBeLessThan(3);
  await agree(page, 'Push');
  await expect(card(page)).toContainText('Uploading');
  await expect(card(page)).toContainText(/\d MB uploaded/);
  await expect(card(page)).toContainText('1 commit, 1 file, at most about 6.3 MB');

  // It stays where it is while the user does something else.
  await page.getByRole('tab', { name: 'History' }).click();
  await expect(card(page)).toBeVisible();
  await card(page).getByRole('button', { name: 'Shrink into the button' }).click();
  const button = page.getByRole('button', { name: /^Push · / });
  await expect(button).toHaveText(/^\d(\.\d)? MB$/);
  await button.click();
  await expect(card(page)).toBeVisible();

  await expect(message(page, 'Pushed shop')).toContainText(/1 commit · 6\.\d MB · took \d+ sec/, { timeout: 20_000 });
  await expect(card(page)).toBeHidden();
  expect(bare.git('rev-parse', 'main')).toBe(repo.git('rev-parse', 'HEAD'));
});

test('a push goes on without the window, and another one can stop it', async ({ page, world, ui }) => {
  const { repo, bare } = shop(world, '--rate 400000');
  const before = bare.git('rev-parse', 'main');
  commitLarge(repo, 'video.bin', 8 * MEGABYTE);
  await open(page, world, [repo]);
  await sync(page, ui, 'Push');
  await agree(page, 'Push');
  await expect(card(page)).toContainText('Uploading');

  const { context, address } = { context: page.context(), address: page.url() };
  await page.close();
  const again = await context.newPage();
  await again.goto(address);
  await expect(card(again)).toContainText('Uploading');
  await card(again).getByRole('button', { name: 'Stop', exact: true }).click();
  const stopped = message(again, 'The push was stopped');
  await expect(stopped).toContainText('Nothing has changed on the server, and your commits are still here.');
  await expect(stopped).not.toHaveAttribute('role', 'alert');
  await expect(card(again)).toBeHidden();
  expect(bare.git('rev-parse', 'main')).toBe(before);
  // Nobody has to read it twice.
  await again.reload();
  await expect(again.getByRole('heading', { level: 1 })).toBeVisible();
  await again.waitForTimeout(1_500);
  await expect(stopped).toBeHidden();
});

test('a line that breaks is explained, and the push can be repeated', async ({ page, world, ui }) => {
  const { repo, bare, line } = shop(world, '--rate 2000000 --drop 3000000');
  commitLarge(repo, 'video.bin', 6 * MEGABYTE);
  await open(page, world, [repo]);
  await sync(page, ui, 'Push');
  await agree(page, 'Push');
  const failed = message(page, 'The push failed: the connection was lost');
  await expect(failed).toContainText(/\d(\.\d)? MB uploaded/);
  await expect(failed).toContainText('The next push starts from the beginning');
  await expect(failed).toHaveAttribute('role', 'alert');

  line('');
  await failed.getByRole('button', { name: 'Push again' }).click();
  await agree(page, 'Push');
  await expect(message(page, 'Pushed')).toBeVisible();
  await expect(failed).toBeHidden();
  expect(bare.git('rev-parse', 'main')).toBe(repo.git('rev-parse', 'HEAD'));
});

test('two projects at once share one card', async ({ page, world, ui }) => {
  const all = ['shop', 'website'].map((name) => {
    const { repo } = shop(world, '--rate 500000', name);
    commitLarge(repo, 'video.bin', 5 * MEGABYTE);
    return repo;
  });
  await open(page, world, all);
  await sync(page, ui, 'Push');
  await agree(page, 'Push');
  await expect(card(page)).toContainText('shop');
  await page.getByRole('button', { name: /^website/ }).first().click();
  await expect(page.getByRole('heading', { level: 1 })).toContainText('website');
  await sync(page, ui, 'Push');
  // It would lie on the buttons of the window.
  await expect(page.getByRole('dialog')).toBeVisible();
  await expect(card(page)).toBeHidden();
  await agree(page, 'Push');
  await expect(card(page)).toContainText('2 transfers are under way');
  await expect(message(page, 'Pushed shop')).toBeVisible({ timeout: 20_000 });
  await expect(message(page, 'Pushed website')).toBeVisible({ timeout: 20_000 });
});
