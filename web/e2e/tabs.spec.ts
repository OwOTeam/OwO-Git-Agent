import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { diverged, expect, open, speak, test } from './world';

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
  [1280, 'dark'],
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
  await page.setViewportSize({ width: 1000, height: 800 });
  const repo = world.repo('online-shop');
  repo.write('menu.txt', 'one\n');
  repo.commit('feat: a menu');
  await open(page, world, [repo]);
  await speak(page, 'de');
  await settled(page);
  const now = () => places(page, PLACES[ui]);
  const row = page.locator(PLACES[ui].row);
  // Narrow enough that a good part is out of sight, however many views there are and however long their names.
  const hidden = () => row.evaluate((area) => area.scrollWidth - area.clientWidth);
  for (let width = 980; width >= 660 && (await hidden()) < 60; width -= 20) {
    await page.setViewportSize({ width, height: 800 });
    await settled(page);
  }
  expect(await hidden()).toBeGreaterThanOrEqual(60);
  expect(await now()).toMatchObject({ fits: false, left: 0 });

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

test('the tabs make room for a sidebar and a narrow file still opens its difference', async ({ page, world, ui }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  const repo = world.repo('shop');
  repo.write('menu.txt', 'one\n');
  repo.commit('feat: a menu');
  repo.write('menu.txt', 'changed price\n');
  await open(page, world, [repo]);
  const tabs = page.locator(PLACES[ui].row);
  const allVisible = async () => {
    await settled(page);
    // In the glass interface they stay in one line beside the buttons, and are dragged.
    if (ui === 'glass') return expect(await places(page, PLACES.glass)).toMatchObject({ rows: 1, inSight: true });
    const hidden = await tabs.evaluate((row) => {
      const area = row.getBoundingClientRect();
      return [...row.querySelectorAll('[role=tab]')].filter((tab) => {
        const box = tab.getBoundingClientRect();
        return box.left < area.left - 1 || box.right > area.right + 1 || tab.scrollWidth > tab.clientWidth + 1;
      }).map((tab) => tab.textContent);
    });
    expect(hidden).toEqual([]);
  };
  await expect(tabs.getByRole('tab', { name: 'GitHub' })).toBeVisible();
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await expect(page.getByLabel('Your question')).toBeVisible();
  await allVisible();
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await allVisible();
  await page.getByRole('button', { name: ui === 'glass' ? 'Hide projects' : 'Fold the project list' }).click();
  await allVisible();
  await page.setViewportSize({ width: 860, height: 720 });
  if (ui === 'glass') {
    await allVisible();
    await expect(page.locator('.top')).toHaveAttribute('data-lines', 'one');
    // The rim and the shadow of the glass lie outside of its box. Cut off, it cannot be seen on white.
    await expect(page.locator('.top > .views')).toHaveCSS('overflow', 'visible');
    // The last button is round like its neighbour, not pressed flat by the tabs.
    const ask = (await page.getByRole('button', { name: 'Ask AI' }).boundingBox())!;
    expect(Math.abs(ask.width - ask.height)).toBeLessThanOrEqual(1);
    const more = page.getByRole('button', { name: 'More ways to sync' });
    await more.press('Enter');
    await expect(page.getByRole('menu')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(more).toBeFocused();
    await expect(more).toHaveCSS('outline-style', 'solid');
    await expect(more).toHaveCSS('outline-offset', '-3px');
  }
  await page.locator('.change-part [data-path-file=open][title="menu.txt"]').click();
  await expect(page.getByText('changed price', { exact: false }).first()).toBeInViewport();
  if (ui === 'glass') {
    await page.getByRole('button', { name: 'Back', exact: true }).click();
    await expect(page.locator('.change-part [title="menu.txt"]').first()).toBeInViewport();
  }
});

test('on a narrow screen a conflict still leaves both ends of the glass toolbar readable', async ({ page, world, ui }) => {
  test.skip(ui !== 'glass', 'the classic tab row scrolls');
  await page.setViewportSize({ width: 860, height: 720 });
  const repo = diverged(world);
  expect(() => repo.git('merge', 'main')).toThrow();
  await open(page, world, [repo]);
  const tabs = page.locator(PLACES.glass.row);
  await expect(tabs.getByRole('tab', { name: /Conflicts/ })).toHaveAttribute('aria-selected', 'true');
  await speak(page, 'de');
  await settled(page);
  for (const name of [/GitHub/, /Änderungen/]) {
    const tab = tabs.getByRole('tab', { name });
    await tab.click();
    await expect(tab).toHaveAttribute('aria-selected', 'true');
    // Whoever chooses one sees it whole, wherever the row was before.
    await expect(async () => expect(await places(page, PLACES.glass)).toMatchObject({ rows: 1, inSight: true })).toPass({ timeout: 3_000 });
    await expect(tab).toBeInViewport({ ratio: 1 });
  }
});

test('German navigation balances whole tabs at large text sizes', async ({ page, world, ui }) => {
  test.skip(ui === 'glass', 'there the row stays in one line and is dragged');
  await page.setViewportSize({ width: 1360, height: 860 });
  await open(page, world, [world.repo('shop')]);
  await speak(page, 'de');
  await page.getByRole('button', { name: 'KI fragen' }).click();
  await page.evaluate(() => { document.documentElement.style.fontSize = '200%'; });
  await settled(page);
  const row = page.locator(PLACES[ui].row);
  const counts = await row.getByRole('tab').evaluateAll((buttons) => {
    const lines = new Map<number, number>();
    for (const button of buttons) {
      const y = Math.round(button.getBoundingClientRect().top);
      lines.set(y, (lines.get(y) ?? 0) + 1);
    }
    return [...lines.values()];
  });
  expect(counts.length).toBeGreaterThan(1);
  expect(Math.min(...counts)).toBeGreaterThan(1);
  expect(Math.max(...counts) - Math.min(...counts)).toBeLessThanOrEqual(1);
  expect((await places(page, PLACES[ui])).fits).toBe(true);
});
