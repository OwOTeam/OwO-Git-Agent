import type { Locator } from '@playwright/test';
import { expect, open, test } from './world';
import { settled } from './checks';

// Without this the browser of the tests has no scroll bars at all.
test.use({ launchOptions: { ignoreDefaultArgs: ['--hide-scrollbars'] }, viewport: { width: 1200, height: 620 } });

/** The width of the lane, and how its bar looks at this moment. */
const bar = (area: Locator) =>
  area.evaluate((element: HTMLElement) => {
    const thumb = getComputedStyle(element, '::-webkit-scrollbar-thumb');
    return {
      lane: element.offsetWidth - element.clientWidth,
      hidden: thumb.backgroundColor === 'rgba(0, 0, 0, 0)',
      round: parseFloat(thumb.borderTopLeftRadius) > 4,
      scrolls: element.scrollHeight > element.clientHeight,
    };
  });

for (const scheme of ['light', 'dark'] as const) {
  test(`the bars of the sidebar hide until somebody uses it, ${scheme}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const shop = world.repo('shop');
    for (let at = 10; at < 60; at++) shop.write(`part-${at}.txt`, `${at}\n`);
    shop.commit('feat: many parts');
    shop.write('part-10.txt', Array.from({ length: 90 }, (_, line) => `line ${line} ${'and more '.repeat(30)}`).join('\n'));
    await open(page, world, [shop, ...Array.from({ length: 12 }, (_, at) => world.repo(`other-${at}`))]);
    await settled(page);
    const projects = page.locator('[data-tour=projects]');
    const files = page.getByRole('tree');
    const shoot = async (name: string) => {
      if (process.env.SCREENSHOTS) await page.screenshot({ path: `${process.env.SCREENSHOTS}/${ui}-bars-${name}-${scheme}.png` });
    };

    // At rest there is only the room for them.
    await page.mouse.move(900, 300);
    for (const area of [projects, files]) {
      await expect.poll(() => bar(area)).toEqual({ lane: 10, hidden: true, round: true, scrolls: true });
    }
    await shoot('rest');

    // The pointer brings them, and nothing moves.
    const before = await projects.getByRole('button').first().boundingBox();
    await projects.hover();
    for (const area of [projects, files]) await expect.poll(() => bar(area)).toEqual({ lane: 10, hidden: false, round: true, scrolls: true });
    expect(await projects.getByRole('button').first().boundingBox()).toEqual(before);
    await page.waitForTimeout(200);
    await shoot('used');
    await page.mouse.move(900, 300);
    await expect.poll(async () => (await bar(files)).hidden).toBe(true);

    // So does scrolling without a pointer, and only for the list that moves.
    await files.evaluate((element) => element.scrollBy(0, 40));
    await expect.poll(async () => (await bar(files)).hidden).toBe(false);
    expect((await bar(projects)).hidden).toBe(true);
    await expect.poll(async () => (await bar(files)).hidden).toBe(true);

    // And the keyboard.
    await page.locator('nav').getByPlaceholder('Find a project').focus();
    await page.keyboard.press('Tab');
    await expect.poll(async () => (await bar(projects)).hidden).toBe(false);
  });
}

test('who asked for more contrast sees the bars all the time', async ({ page, world }) => {
  await page.emulateMedia({ contrast: 'more' });
  await open(page, world, Array.from({ length: 16 }, (_, at) => world.repo(`shop-${at}`)));
  await page.mouse.move(900, 300);
  await expect.poll(() => bar(page.locator('[data-tour=projects]'))).toEqual({ lane: 10, hidden: false, round: true, scrolls: true });
});

test('settings fades the bottom edge while more content lies below and clears it at the end', async ({ page, world, ui }) => {
  await open(page, world, [world.repo('shop')]);
  await page.keyboard.press('Control+,');
  const scroller = page.locator(ui === 'glass' ? '.sheet-b' : '.dialog__body > .settings');
  await expect(scroller).toHaveAttribute('data-more-below', '');
  await scroller.evaluate((element) => element.scrollTo({ top: element.scrollHeight, behavior: 'instant' }));
  await expect(scroller).not.toHaveAttribute('data-more-below');
});
