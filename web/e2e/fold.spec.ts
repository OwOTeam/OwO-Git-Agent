import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { call, expect, open, test } from './world';

/** The parts that are moving at this moment. One that leaves has only an old picture. */
const moving = (page: Page) =>
  page.evaluate(() => {
    const parts = document.getAnimations().flatMap(({ effect }) => {
      const part = effect instanceof KeyframeEffect && effect.pseudoElement?.match(/^::view-transition-\w+\((.+)\)$/);
      return part ? [part[1]!] : [];
    });
    return [...new Set(parts)];
  });

test('the sidebar slides, and everything beside it moves along', async ({ page, world, ui }) => {
  test.skip(ui !== 'glass', 'the original interface folds its sidebar to a narrow strip');
  await page.setViewportSize({ width: 1360, height: 860 });
  const repo = world.repo('shop');
  repo.write('menu.txt', 'one\n');
  repo.commit('feat: a menu');
  repo.write('menu.txt', 'two\n');
  await open(page, world, [repo]);
  const side = page.locator('.side');
  const left = async () => (await page.locator('.left').boundingBox())!.x;
  const hide = page.getByRole('button', { name: 'Hide projects' });
  const show = page.getByRole('button', { name: 'Show projects' });
  await settled(page);
  const before = await left();

  // Slow enough to look at it halfway.
  await page.evaluate(() => document.documentElement.style.setProperty('--slow', '1500ms'));
  await hide.click();
  await expect.poll(() => moving(page)).toEqual(expect.arrayContaining(['side', 'left', 'right', 'top-start', 'top-end']));
  if (process.env.SCREENSHOTS) await page.screenshot({ path: `${process.env.SCREENSHOTS}/glass-fold-halfway.png` });
  await settled(page);
  await expect(side).toBeHidden();
  expect(await left()).toBeLessThan(before);
  await expect(page.locator('html')).not.toHaveAttribute('data-folding');
  await check(page, 'glass-folded');

  // A second click does not wait for the first one.
  await show.click();
  await hide.click();
  await show.click();
  await settled(page);
  await expect(side).toBeVisible();
  expect(await left()).toBe(before);
  await expect(page.locator('html')).not.toHaveAttribute('data-folding');

  // Without motion it is simply there.
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), motion: 'off' });
  await page.reload();
  await hide.click();
  await expect(side).toBeHidden();
  expect(await moving(page)).toEqual([]);
});
