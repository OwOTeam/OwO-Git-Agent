import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { expect, open, speak, test } from './world';

/** The row that scrolls, and what it lies in. */
const PLACES = {
  glass: { row: '.top .tab-row', bar: '.top' },
  classic: { row: '.tabs--main', bar: '.project__main' },
};

/** Where the tabs are, measured in the page. */
const places = (page: Page, { row, bar }: { row: string; bar: string }) =>
  page.evaluate(
    ([row, bar]) => {
      const middle = (box: DOMRect) => box.left + box.width / 2;
      const area = document.querySelector(row!)!;
      const tabs = [...area.querySelectorAll('[role=tab]')].map((tab) => tab.getBoundingClientRect());
      const box = area.getBoundingClientRect();
      const fits = area.scrollWidth <= area.clientWidth;
      const seen = fits ? { left: tabs[0]!.left, right: tabs.at(-1)!.right } : box;
      const chosen = area.querySelector('[aria-selected=true]')!.getBoundingClientRect();
      return {
        aside: Math.round((seen.left + seen.right) / 2 - middle(document.querySelector(bar!)!.getBoundingClientRect())),
        rows: new Set(tabs.map((tab) => Math.round(tab.top))).size,
        fits,
        left: Math.round(area.scrollLeft),
        inSight: chosen.left >= box.left - 1 && chosen.right <= box.right + 1,
      };
    },
    [row, bar],
  );

for (const [width, scheme] of [
  [1500, 'light'],
  [1360, 'light'],
  [1100, 'dark'],
  [860, 'light'],
] as const) {
  test(`the tabs are in the middle in every language: ${width}px`, async ({ page, world, ui }) => {
    test.slow();
    await page.setViewportSize({ width, height: 800 });
    await page.emulateMedia({ colorScheme: scheme });
    const repo = world.repo('online-shop');
    repo.write('menu.txt', 'one\n');
    repo.commit('feat: a menu');
    await open(page, world, [repo]);
    for (const language of ['zh-CN', 'en', 'de'] as const) {
      await speak(page, language);
      await settled(page);
      const now = await places(page, PLACES[ui]);
      expect(Math.abs(now.aside), language).toBeLessThanOrEqual(2);
      expect(now, language).toMatchObject({ rows: 1, inSight: true });
      await check(page, `${ui}-tabs-${language}-${width}`);
    }
    // An open file is one more tab.
    if (width < 1000) return;
    const show = page.getByRole('button', { name: 'Projekte anzeigen' });
    if (await show.isVisible()) await show.click();
    await page.getByRole('treeitem', { name: 'menu.txt' }).click();
    await expect(page.getByRole('tab', { name: 'Datei' })).toHaveAttribute('aria-selected', 'true');
    await settled(page);
    const now = await places(page, PLACES[ui]);
    expect(Math.abs(now.aside)).toBeLessThanOrEqual(2);
    expect(now).toMatchObject({ rows: 1, inSight: true });
    await check(page, `${ui}-tabs-file-${width}`);
  });
}

test('tabs that do not fit are reached by dragging, and the chosen one stays in sight', async ({ page, world, ui }) => {
  await page.setViewportSize({ width: ui === 'glass' ? 1100 : 860, height: 800 });
  const repo = world.repo('online-shop');
  repo.write('menu.txt', 'one\n');
  repo.commit('feat: a menu');
  await open(page, world, [repo]);
  await speak(page, 'de');
  await settled(page);
  const now = () => places(page, PLACES[ui]);
  expect(await now()).toMatchObject({ fits: false, left: 0 });

  const row = page.locator(PLACES[ui].row);
  const box = (await row.boundingBox())!;
  const drag = async (from: number, to: number) => {
    await page.mouse.move(box.x + box.width * from, box.y + box.height / 2);
    await page.mouse.down();
    await page.mouse.move(box.x + box.width * to, box.y + box.height / 2, { steps: 8 });
    await page.mouse.up();
  };
  const github = page.getByRole('tab', { name: 'GitHub' });
  for (let time = 0; time < 3; time++) await drag(0.8, 0.1);
  await expect(github).toBeInViewport({ ratio: 0.98 });
  // Dragging chooses nothing, although it began and ended on a tab.
  await expect(page.getByRole('tab', { name: 'Änderungen' })).toHaveAttribute('aria-selected', 'true');
  const far = (await now()).left;
  expect(far).toBeGreaterThan(0);

  // A number that appears does not take the row back to where it was.
  repo.write('new.txt', 'x\n');
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect(page.getByRole('tab', { name: 'Änderungen 1' })).toBeAttached();
  expect((await now()).left).toBeGreaterThan(0);

  await github.click();
  await expect(github).toHaveAttribute('aria-selected', 'true');
  await settled(page);
  expect((await now()).inSight).toBe(true);
  expect((await now()).left).toBeGreaterThan(0);
  await check(page, `${ui}-tabs-dragged`);
  for (let at = 0; at < 12; at++) repo.write(`new-${at}.txt`, 'x\n');
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect(page.getByRole('tab', { name: 'Änderungen 13' })).toBeAttached();
  await settled(page);
  expect(await now()).toMatchObject({ inSight: true });

  // The keys bring each tab into sight, too.
  await github.press('Home');
  await expect(page.getByRole('tab', { name: /Änderungen/ })).toHaveAttribute('aria-selected', 'true');
  await expect(async () => expect(await now()).toMatchObject({ inSight: true, left: 0 })).toPass({ timeout: 3_000 });
});
