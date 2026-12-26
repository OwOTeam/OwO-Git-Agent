import type { Page } from '@playwright/test';
import { check } from './checks';
import { test } from './outside';
import { widths } from './phones';
import { call, expect, open } from './world';

const LONG = 'feature/2026-12-24-rework-the-whole-payment-and-invoice-workflow-for-customers';

/** Everything that is needed at a glance, however narrow the window is. */
async function facts(page: Page) {
  const bar = page.locator('.top, .topbar').first();
  await expect(bar.getByText('Private', { exact: true }).filter({ visible: true })).toHaveCount(1);
  await expect(bar.getByText('Mine', { exact: true }).filter({ visible: true })).toHaveCount(1);
}

/** The glass interface never breaks a name. What does not fit runs through while the pointer is on it. */
async function onOneLine(page: Page) {
  const broken = await page.evaluate(() => {
    const names = document.querySelectorAll(
      '.title .branch > span, .proj small, .labels > .tag > span:first-of-type, .rows .name',
    );
    return [...names]
      .filter((name) => name.checkVisibility())
      .filter((name) => name.getBoundingClientRect().height > 2 * parseFloat(getComputedStyle(name).fontSize))
      .map((name) => name.textContent);
  });
  expect(broken).toEqual([]);
}

test('long names stay on one line, and visibility and owner stay visible', async ({ page, world, outside, ui }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  repo.git('remote', 'add', 'origin', 'https://github.com/ann/shop.git');
  repo.git('switch', '-q', '-c', LONG);
  repo.git('branch', `${LONG}-second-try`);
  outside.standings['ann/shop'] = { isPrivate: true, owner: { __typename: 'User', login: 'ann' } };
  await open(page, world, [repo]);
  await call(page, 'PUT', '/github/token', { token: 'token' });
  await page.reload();
  await expect(page.locator('.standing, .standing-mark').first()).toBeAttached();
  for (const width of widths([1920, 1360, 1024, 768, 390, 320])) {
    await page.setViewportSize({ width, height: 860 });
    await page.getByRole('tab', { name: 'History' }).click();
    await facts(page);
    if (ui === 'glass') await onOneLine(page);
    await check(page, `${ui}-long-history-${width}`);
    await page.getByRole('tab', { name: 'Branches and backups' }).click();
    await check(page, `${ui}-long-branches-${width}`);
  }
  if (ui !== 'glass') return;
  await page.setViewportSize({ width: 1360, height: 860 });
  const name = page.locator('.title .branch > span');
  await name.hover();
  await expect.poll(() => name.evaluate((element) => element.scrollLeft), { timeout: 15_000 }).toBeGreaterThan(100);
  await page.mouse.move(5, 5);
  await expect.poll(() => name.evaluate((element) => element.scrollLeft)).toBe(0);
});
