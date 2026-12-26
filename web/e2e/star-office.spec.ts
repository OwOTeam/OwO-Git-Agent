import type { Page } from '@playwright/test';
import { drawn, lendGraphics, SOFTWARE, still } from './graphics';
import { showOffices } from './offices';
import { desks } from './workshop';
import { call, expect, openView, test } from './world';

test.use({ launchOptions: SOFTWARE });
test.beforeEach(async ({ page }) => {
  await lendGraphics(page);
  await page.emulateMedia({ reducedMotion: 'reduce' });
});

const picture = (page: Page, name: string) => (process.env.SCREENSHOTS ? page.screenshot({ path: `${process.env.SCREENSHOTS}/${name}.png` }) : undefined);

/** Loads the page again, with the office in view. */
async function again(page: Page) {
  await page.reload();
  await openView(page, 'Board');
  await expect(page.locator('.solid canvas')).toBeVisible();
  await still(page);
  return drawn(page);
}

for (const theme of ['light', 'dark'] as const) {
  test(`a star hangs in the office, and an owl sits above its door, ${theme}`, async ({ page, world, ui }) => {
    await desks(page, world, 'en', 'solid');
    await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), theme });
    const before = await again(page);

    // As if it had been given on the page of GitHub.
    expect(await call(page, 'POST', '/keepsake')).toEqual({ first: true, number: null });
    const hung = await again(page);
    expect(hung.triangles).toBeGreaterThan(before.triangles);
    await picture(page, `${ui}-star-office-${theme}`);

    // Put away, the office is as it was, and it does not take a new start to see that.
    const { pictures } = await drawn(page);
    await page.getByRole('button', { name: 'Settings', exact: true }).click();
    await page.getByRole('tab', { name: 'About' }).click();
    await page.getByRole('switch', { name: 'Show your star in the office' }).click();
    await expect.poll(async () => (await drawn(page)).pictures).toBeGreaterThan(pictures);
    await still(page);
    expect((await drawn(page)).triangles).toBe(before.triangles);
  });
}

test('a full office still has room for both, and costs hardly more', async ({ page, world, ui }) => {
  await showOffices(page, world, 'en', 'solid', true);
  await call(page, 'POST', '/keepsake');
  const { calls, triangles } = await again(page);
  expect(calls).toBeLessThanOrEqual(150);
  expect(triangles).toBeLessThanOrEqual(150_000);
  await picture(page, `${ui}-star-office-full`);
});
