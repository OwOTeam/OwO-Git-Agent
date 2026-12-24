import type { Locator, Page } from '@playwright/test';
import { check, settled } from './checks';
import { talk } from './talks';
import { call, expect, open, openView, test } from './world';

/** Whether something is in sight, and not only somewhere in what scrolls. */
async function inSight(item: Locator, area: Locator) {
  const [inner, outer] = [(await item.boundingBox())!, (await area.boundingBox())!];
  return (
    inner.x >= outer.x - 1 &&
    inner.x + inner.width <= outer.x + outer.width + 1 &&
    inner.y >= outer.y - 1 &&
    inner.y + inner.height <= outer.y + outer.height + 1
  );
}

const speak = async (page: Page, language: 'de' | 'en' | 'zh-CN') => {
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), language });
  await page.reload();
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
};

for (const [width, language, scheme] of [
  [390, 'en', 'light'],
  [320, 'de', 'dark'],
] as const) {
  test(`the chosen section of the settings is in sight: ${width}px`, async ({ page, world, ui }) => {
    await page.setViewportSize({ width, height: 700 });
    await page.emulateMedia({ colorScheme: scheme });
    await open(page, world, [world.repo('shop')]);
    await speak(page, language);
    await page.keyboard.press('Control+,');
    const dialog = page.getByRole('dialog');
    const row = dialog.getByRole('tablist');
    const tabs = row.getByRole('tab');
    await expect(tabs.first()).toBeVisible();
    // One row, however many there are.
    const tops = await tabs.evaluateAll((all) => all.map((tab) => Math.round(tab.getBoundingClientRect().top)));
    expect(new Set(tops).size).toBe(1);
    for (let at = 1; at < (await tabs.count()); at++) {
      await page.keyboard.press(at === 1 ? 'Tab' : 'ArrowRight');
      const tab = tabs.nth(at);
      if (at === 1) await tab.click();
      await expect(tab).toHaveAttribute('aria-selected', 'true');
      await expect(async () => expect(await inSight(tab, row)).toBe(true)).toPass({ timeout: 3_000 });
    }
    await check(page, `${ui}-reach-settings-${width}`);
    if (ui === 'classic') return;
    // Scrolling the content leaves the row where it is.
    await tabs.nth(2).click();
    await settled(page);
    const before = await row.boundingBox();
    await dialog.getByRole('tabpanel').locator('button, input, select, p').last().scrollIntoViewIfNeeded();
    expect(await row.boundingBox()).toEqual(before);
  });
}

for (const [width, scheme] of [
  [1360, 'light'],
  [390, 'dark'],
] as const) {
  test(`a long card can be saved without scrolling: ${width}px`, async ({ page, world, ui }) => {
    await page.setViewportSize({ width, height: 700 });
    await page.emulateMedia({ colorScheme: scheme });
    const repo = world.repo('shop');
    repo.write('a.txt', '1\n');
    repo.commit('feat: start');
    talk(world, repo, 'a', {
      title: '[WIP] Single sign-on',
      request: 'Let customers sign in with their own accounts',
      steps: Object.fromEntries(Array.from({ length: 12 }, (_, at) => [`Step ${at + 1}: ${'think of everything that can go wrong, '.repeat(4)}`, false])),
    });
    await open(page, world, [repo]);
    await openView(page, 'Board');
    await page.getByRole('region', { name: 'In progress', exact: true }).getByRole('button', { name: /^Single sign-on/ }).click();
    const dialog = page.getByRole('dialog');
    await expect(dialog.getByText('Step 12:')).toBeAttached();
    await settled(page);
    for (const name of ['Save', 'Cancel']) {
      const button = dialog.getByRole('button', { name, exact: true });
      await expect(button).toBeInViewport({ ratio: 1 });
      expect(await inSight(button, dialog)).toBe(true);
    }
    await check(page, `${ui}-reach-card-${width}`);
    // The buttons are outside of what scrolls, but they still belong to the form.
    const title = dialog.getByRole('textbox', { name: 'Title' });
    await title.fill('Sign in with one account');
    if (ui === 'glass') await title.press('Enter');
    else await dialog.getByRole('button', { name: 'Save' }).click();
    await expect(dialog).toBeHidden();
    await expect(page.getByRole('button', { name: /^Sign in with one account/ })).toBeVisible();
  });
}

test('on a phone the views have short names', async ({ page, world, ui }) => {
  await page.setViewportSize({ width: 320, height: 700 });
  await open(page, world, [world.repo('shop')]);
  for (const [language, short, whole] of [
    ['de', 'Branches', 'Branches und Sicherungen'],
    ['zh-CN', '分支', '分支与备份'],
    ['en', 'Branches', 'Branches and backups'],
  ] as const) {
    await speak(page, language);
    const tab = page.getByRole('tab', { name: whole });
    await expect(tab).toHaveText(short);
    const lines = await tab.locator('span').first().evaluate((element) => {
      const range = document.createRange();
      range.selectNodeContents(element);
      return new Set([...range.getClientRects()].map((box) => Math.round(box.top))).size;
    });
    expect(lines).toBe(1);
  }
  await page.getByRole('tab', { name: 'Branches and backups' }).click();
  // A heading always has something below it.
  await expect(page.getByText('No branches on the remote yet')).toBeVisible();
  await page.getByRole('searchbox', { name: 'Filter branches' }).fill('nothing like it');
  await expect(page.getByText('No branch matches')).toBeVisible();
  await check(page, `${ui}-reach-branches-320`);
});
