import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { test } from './outside';
import { widths } from './phones';
import { call, expect, open, type World } from './world';

async function about(page: Page) {
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('tab', { name: 'About' }).click();
  return page.getByRole('tabpanel', { name: 'About' });
}

test('one click gives this program a star, and another one takes it back', async ({ page, world, outside, ui }) => {
  await open(page, world, [world.repo('shop')]);
  await call(page, 'PUT', '/github/token', { token: 'good' });
  const area = await about(page);
  await area.getByRole('button', { name: 'Star on GitHub' }).click();
  await expect(page.getByText('Starred. Thank you for your support!')).toBeVisible();
  const given = area.getByRole('button', { name: 'Starred. Click again to take the star back' });
  await expect(given).toBeFocused();
  expect(outside.hub.starred).toBe(true);
  // The owl says thank you (`star-thanks.spec`). Escape sends only it away.
  await page.keyboard.press('Escape');
  await expect(page.locator('.thanks')).toHaveCount(0);
  await expect(given).toBeFocused();
  await check(page, `${ui}-star-given`);

  // It is still known the next time.
  await page.reload();
  await about(page);
  await given.click();
  await expect(area.getByRole('button', { name: 'Star on GitHub' })).toBeVisible();
  expect(outside.hub.starred).toBe(false);
});

test('without a sign-in, a window asks for a star on GitHub, but only after a click', async ({ page, world, outside, ui }) => {
  await open(page, world, [world.repo('shop')]);
  const area = await about(page);
  const give = area.getByRole('button', { name: 'Star on GitHub' });
  await expect(give).toBeVisible();
  const asks = page.getByRole('dialog', { name: 'Give OwO! Git Agent a star?' });
  await expect(asks).toHaveCount(0);
  await give.click();
  await expect(asks.getByRole('link', { name: 'Give a star on GitHub' })).toHaveAttribute('href', 'https://github.com/OwOTeam/OwO-Git-Agent');
  const coffee = asks.getByRole('link', { name: 'Buy Me a Coffee' });
  await expect(coffee).toHaveAttribute('href', 'https://buymeacoffee.com/hanskijay');
  await expect(coffee).toHaveAttribute('target', '_blank');
  await settled(page);
  await check(page, `${ui}-star-asks`);
  expect(outside.hub.calls.filter((one) => one.includes('starred'))).toEqual([]);

  await page.keyboard.press('Escape');
  await expect(asks).toHaveCount(0);
  await expect(give).toBeFocused();
  await give.click();
  await asks.getByRole('button', { name: 'Sign in to GitHub' }).click();
  await expect(asks).toHaveCount(0);
  await expect(page.getByRole('tab', { name: 'Signing' })).toHaveAttribute('aria-selected', 'true');
});

test('a token that may not give stars leads to the page of GitHub', async ({ page, world, outside }) => {
  outside.hub.mayStar = false;
  await open(page, world, [world.repo('shop')]);
  await call(page, 'PUT', '/github/token', { token: 'good' });
  await (await about(page)).getByRole('button', { name: 'Star on GitHub' }).click();
  const asks = page.getByRole('dialog', { name: 'Give OwO! Git Agent a star?' });
  await expect(asks).toContainText('GitHub does not allow this for your account or token.');
  await expect(asks.getByRole('link', { name: 'Give a star on GitHub' })).toBeVisible();
  await expect(asks.getByRole('button', { name: 'Sign in to GitHub' })).toHaveCount(0);
});

test('the window fits in every language, dark and on a phone', async ({ page, world, ui }) => {
  await open(page, world, [world.repo('shop')]);
  const settings = await call(page, 'GET', '/settings');
  const words = { 'zh-CN': ['设置', '关于', '在 GitHub 上加星'], de: ['Einstellungen', 'Über', 'Stern auf GitHub geben'] } as const;
  for (const [language, [button, tab, give]] of Object.entries(words)) {
    for (const width of widths([1360, 320])) {
      await call(page, 'PUT', '/settings', { ...settings, language, theme: width === 320 ? 'dark' : 'light' });
      await page.setViewportSize({ width: 1360, height: 860 });
      await page.reload();
      await page.getByRole('button', { name: button, exact: true }).first().click();
      await page.getByRole('tab', { name: tab }).click();
      await page.getByRole('button', { name: give }).click();
      await page.setViewportSize({ width, height: 860 });
      await expect(page.getByRole('link', { name: 'Buy Me a Coffee' })).toBeVisible();
      await settled(page);
      await check(page, `${ui}-star-${language}-${width}`);
    }
  }
});

const asking = (page: Page) => page.getByRole('dialog', { name: 'Give OwO! Git Agent a star?' });

const deeds = (page: Page) => page.evaluate(() => JSON.parse(localStorage.getItem('owo-star-question')!) as { done: number; asksAt: number | null });

/** Has worked with it for a while, and then does one more thing. */
async function works(page: Page, world: World, done = 49, asksAt = 50) {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  await open(page, world, [repo]);
  await page.evaluate((deeds) => localStorage.setItem('owo-star-question', JSON.stringify(deeds)), { done, asksAt });
  await page.getByRole('button', { name: 'Stage all', exact: true }).click();
  await expect.poll(async () => (await deeds(page)).done).toBe(done + 1);
}

test('asks once by itself after a while, and never again after an answer', async ({ page, world, ui }) => {
  await works(page, world, 48);
  await page.waitForTimeout(1000);
  await expect(asking(page)).toHaveCount(0);
  await page.getByRole('button', { name: 'Unstage all' }).click();
  await expect(asking(page)).toBeVisible();
  await settled(page);
  await check(page, `${ui}-star-by-itself`);
  // Beside it nothing happens, because it came up without a click.
  await page.mouse.click(5, 5);
  await expect(asking(page)).toBeVisible();
  // Closing it puts it off, and nothing else.
  await page.keyboard.press('Escape');
  await expect(asking(page)).toHaveCount(0);
  expect(await deeds(page)).toEqual({ done: 50, asksAt: 550 });

  await page.evaluate(() => localStorage.setItem('owo-star-question', JSON.stringify({ done: 549, asksAt: 550 })));
  await page.getByRole('button', { name: 'Stage all', exact: true }).click();
  await asking(page).getByRole('button', { name: 'I already have' }).click();
  await expect(asking(page)).toHaveCount(0);
  expect((await deeds(page)).asksAt).toBeNull();
});

test('whoever is signed in gives the star in the window, and is not asked with one', async ({ page, world, outside }) => {
  await works(page, world, 0);
  await call(page, 'PUT', '/github/token', { token: 'good' });
  await page.evaluate(() => localStorage.setItem('owo-star-question', JSON.stringify({ done: 49, asksAt: 50 })));
  await page.getByRole('button', { name: 'Unstage all' }).click();
  await expect(asking(page).getByRole('button', { name: 'I already have' })).toHaveCount(0);
  await asking(page).getByRole('button', { name: 'Star on GitHub' }).click();
  // The owl says it, and a sentence for those who cannot see it. The window that closes must not take it along.
  await expect(page.locator('.thanks-words')).toContainText('You are star number 128');
  await expect(page.getByRole('status').filter({ hasText: 'Starred. Thank you for your support! You are star number 128' })).toHaveCount(1);
  await expect(asking(page)).toHaveCount(0);
  expect(outside.hub.starred).toBe(true);

  // In a window that does not know it yet, GitHub does.
  await page.evaluate(() => localStorage.setItem('owo-star-question', JSON.stringify({ done: 49, asksAt: 50 })));
  await page.getByRole('button', { name: 'Stage all', exact: true }).click();
  await expect.poll(async () => (await deeds(page)).asksAt).toBeNull();
  await expect(asking(page)).toHaveCount(0);
});

test('does not take the keyboard away from somebody who writes', async ({ page, world }) => {
  await works(page, world, 0);
  await page.evaluate(() => localStorage.setItem('owo-star-question', JSON.stringify({ done: 49, asksAt: 50 })));
  const stage = page.getByRole('button', { name: 'Unstage all' });
  const message = page.getByRole('textbox', { name: /message/i }).first();
  await stage.click();
  await message.focus();
  await message.pressSequentially('feat: write on', { delay: 100 });
  await expect(message).toHaveValue('feat: write on');
  await expect(asking(page)).toHaveCount(0);
  await message.blur();
  await expect(asking(page)).toBeVisible();
});
