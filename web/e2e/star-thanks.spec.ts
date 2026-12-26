import type { Page } from '@playwright/test';
import { rmSync } from 'node:fs';
import { join } from 'node:path';
import { check, checkPlaces, settled } from './checks';
import { test, type Outside } from './outside';
import { onPhone } from './phones';
import { call, expect, open, type World } from './world';

// Nothing in here reaches GitHub: `hub.ts` answers for it, and has 127 stars from others.

const owl = (page: Page) => page.locator('.thanks');
const words = (page: Page) => page.locator('.thanks-words');
const about = (page: Page) => page.getByRole('tabpanel', { name: 'About' });
const give = (page: Page) => about(page).getByRole('button', { name: 'Star on GitHub' });
const given = (page: Page) => about(page).getByRole('button', { name: 'Starred. Click again to take the star back' });

async function openAbout(page: Page) {
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('tab', { name: 'About' }).click();
}

/** Signed in, with the button for the star in view. Without `outside` the sign-in would go to the real GitHub. */
async function begin(page: Page, world: World, outside: Outside, settings: object = {}) {
  expect(outside.hub.starred).toBe(false);
  await open(page, world, [world.repo('shop')]);
  await call(page, 'PUT', '/github/token', { token: 'good' });
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), ...settings });
  await page.reload();
  await openAbout(page);
  await expect(give(page)).toBeVisible();
}

/** Stops everything about the owl at one moment, so that a picture of it is always the same. */
const holdAt = (page: Page, time: number) =>
  owl(page).evaluate((element, at) => {
    for (const one of element.getAnimations({ subtree: true })) {
      one.pause();
      one.currentTime = at;
    }
  }, time);

const boxOf = async (page: Page, part: string) => (await owl(page).locator(part).first().boundingBox())!;

for (const theme of ['light', 'dark'] as const) {
  test(`the star flies from the button into the arms of the owl, ${theme}`, async ({ page, world, outside, ui }) => {
    await begin(page, world, outside, { theme });
    const button = (await give(page).locator('svg').boundingBox())!;
    await give(page).click();
    await expect(owl(page)).toBeVisible();
    const star = '[data-part=turn] .owl-star';

    await holdAt(page, 0);
    const start = await boxOf(page, star);
    expect(Math.abs(start.x + start.width / 2 - button.x - button.width / 2)).toBeLessThan(3);
    expect(Math.abs(start.y + start.height / 2 - button.y - button.height / 2)).toBeLessThan(3);

    await holdAt(page, 420);
    await checkPlaces(page, `${ui}-thanks-1-start-${theme}`);
    await holdAt(page, 1400);
    await checkPlaces(page, `${ui}-thanks-2-middle-${theme}`);
    await expect(words(page)).toHaveCSS('opacity', '0');
    await holdAt(page, 2500);
    await expect(words(page)).toHaveText('Thank you!You are star number 128');
    await check(page, `${ui}-thanks-3-end-${theme}`);
    // The owl stands on the lower edge of the window and holds it. Nothing of it is cut off.
    const [end, drawing] = [await boxOf(page, star), (await owl(page).locator('svg').boundingBox())!];
    expect(end.x).toBeGreaterThan(drawing.x);
    expect(end.x + end.width).toBeLessThan(drawing.x + drawing.width);
    expect(end.y + end.height).toBeLessThan(page.viewportSize()!.height);
    expect(Math.abs(drawing.y + drawing.height - page.viewportSize()!.height)).toBeLessThan(2);
  });
}

test('it goes away by itself, and stays small in the settings', async ({ page, world, outside }) => {
  await begin(page, world, outside);
  await expect(page.getByRole('switch', { name: 'Show your star in the office' })).toHaveCount(0);
  await give(page).click();
  await expect(owl(page)).toBeVisible();
  expect(outside.hub.starred).toBe(true);
  const keepsake = page.getByRole('switch', { name: 'Show your star in the office' });
  await expect(keepsake).toBeChecked();
  await expect(owl(page)).toHaveCount(0, { timeout: 15_000 });

  await keepsake.press('Space');
  await expect(keepsake).not.toBeChecked();
  await expect(keepsake).toBeFocused();
  expect(await call(page, 'GET', '/keepsake')).toEqual({ has_star: true, put_away: true });
  await page.reload();
  await openAbout(page);
  await expect(keepsake).not.toBeChecked();
});

test('nothing waits for it: everything can be clicked, and Escape skips only the owl', async ({ page, world, outside }) => {
  await begin(page, world, outside);
  await give(page).click();
  await expect(owl(page)).toBeVisible();
  await expect(given(page)).toBeFocused();
  await holdAt(page, 1000);
  // Whatever lies below the owl gets the click.
  const { x, y, width, height } = (await owl(page).locator('svg').boundingBox())!;
  expect(await page.evaluate(([left, top]) => document.elementFromPoint(left!, top!)?.closest('.thanks') === null, [x + width / 2, y + height / 2])).toBe(true);
  await page.getByRole('tab', { name: 'Signing' }).click();
  await expect(page.getByRole('tab', { name: 'Signing' })).toHaveAttribute('aria-selected', 'true');
  await expect(owl(page)).toBeVisible();

  await page.keyboard.press('Escape');
  await expect(owl(page)).toHaveCount(0);
  await expect(page.getByRole('tab', { name: 'Signing' })).toBeVisible();
});

test('only the first star is celebrated', async ({ page, world, outside }) => {
  await begin(page, world, outside);
  await give(page).click();
  await expect(owl(page)).toBeVisible();
  await page.keyboard.press('Escape');
  await given(page).click();
  await expect(page.getByText('Star taken back')).toBeVisible();
  await expect(page.getByRole('switch', { name: 'Show your star in the office' })).toHaveCount(0);
  await give(page).click();
  // The message from before says it instead.
  await expect(page.getByRole('status').filter({ hasText: 'Starred. Thank you for your support!' })).toBeVisible();
  await expect(owl(page)).toHaveCount(0);
});

test('without the star there is no owl, and whoever says to have given one sees it without a number', async ({ page, world, outside, ui }) => {
  outside.hub.mayStar = false;
  await begin(page, world, outside);
  await give(page).click();
  const asks = page.getByRole('dialog', { name: 'Give OwO! Git Agent a star?' });
  await expect(asks).toBeVisible();
  await expect(owl(page)).toHaveCount(0);
  expect(await call(page, 'GET', '/keepsake')).toEqual({ has_star: false, put_away: false });

  await asks.getByRole('button', { name: 'I already have' }).click();
  await expect(asks).toHaveCount(0);
  await expect(owl(page)).toBeVisible();
  await holdAt(page, 2500);
  await expect(words(page)).toHaveText('Thank you!So glad to have your star');
  await check(page, `${ui}-thanks-without-number`);
  await page.keyboard.press('Escape');
  await give(page).click();
  await asks.getByRole('button', { name: 'I already have' }).click();
  await expect(asks).toHaveCount(0);
  await expect(owl(page)).toHaveCount(0);
});

test('a number that GitHub does not say is left out', async ({ page, world, outside }) => {
  outside.hub.stars = null;
  await begin(page, world, outside);
  await give(page).click();
  await expect(words(page)).toContainText('So glad to have your star');
  expect(outside.hub.starred).toBe(true);
});

test('without motion the last picture is there at once', async ({ page, world, outside, ui }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await begin(page, world, outside);
  await give(page).click();
  await expect(owl(page)).toBeVisible();
  const looks = () => owl(page).evaluate((element) => [...element.querySelectorAll('[data-part]')].map((part) => [part.getAttribute('data-part'), getComputedStyle(part).transform, getComputedStyle(part).opacity]));
  const still = await looks();
  // Only the clock runs.
  expect(await owl(page).evaluate((element) => element.getAnimations({ subtree: true }).length)).toBe(1);
  await holdAt(page, 2500);
  await expect(words(page)).toHaveText('Thank you!You are star number 128');
  await check(page, `${ui}-thanks-still`);

  // With motion, it ends with exactly this.
  await page.keyboard.press('Escape');
  await given(page).click();
  await expect(give(page)).toBeVisible();
  rmSync(join(world.folder, 'home', 'star.json'));
  await page.emulateMedia({ reducedMotion: 'no-preference' });
  await give(page).click();
  await expect(owl(page)).toBeVisible();
  await holdAt(page, 2500);
  expect(await looks()).toEqual(still);
});

test('screen readers hear one sentence, once', async ({ page, world, outside }) => {
  await begin(page, world, outside);
  await page.evaluate(() => {
    const heard: string[] = ((window as unknown as { heard: string[] }).heard = []);
    new MutationObserver((changes) => {
      for (const { target, addedNodes } of changes) {
        const place = (target instanceof Element ? target : target.parentElement)?.closest('[role=status], [role=alert], [aria-live]');
        if (place && !place.closest('[aria-hidden=true]') && addedNodes.length && place.textContent) heard.push(place.textContent);
        for (const node of addedNodes) if (node instanceof Element && node.matches('[role=status], [role=alert]') && node.textContent) heard.push(node.textContent);
      }
    }).observe(document.body, { childList: true, subtree: true, characterData: true });
  });
  await give(page).click();
  await expect(owl(page)).toHaveAttribute('aria-hidden', 'true');
  const sentence = 'Starred. Thank you for your support! You are star number 128';
  await expect(page.getByRole('status').filter({ hasText: sentence })).toHaveCount(1);
  await settled(page);
  const heard = await page.evaluate(() => (window as unknown as { heard: string[] }).heard);
  expect(heard.filter((one) => /star/i.test(one))).toEqual([sentence]);
});

test('it fits in every language, in a narrow window and on a phone', async ({ page, world, outside, ui }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await begin(page, world, outside);
  const settings = await call(page, 'GET', '/settings');
  const names = { 'zh-CN': ['设置', '关于', '在 GitHub 上加星', '谢谢你！你是第 128 颗星'], de: ['Einstellungen', 'Über', 'Stern auf GitHub geben', 'Danke dir!Du bist Stern Nummer 128'] } as const;
  for (const [language, [button, tab, star, said]] of Object.entries(names)) {
    await call(page, 'DELETE', '/github/star');
    rmSync(join(world.folder, 'home', 'star.json'), { force: true });
    await call(page, 'PUT', '/settings', { ...settings, language });
    // In a narrow window, the way to the settings is another one.
    await page.setViewportSize({ width: 1360, height: 860 });
    await page.reload();
    await page.getByRole('button', { name: button, exact: true }).first().click();
    await page.getByRole('tab', { name: tab }).click();
    await page.setViewportSize({ width: 860, height: 700 });
    await page.getByRole('button', { name: star }).click();
    await expect(words(page)).toHaveText(said);
    await holdAt(page, 2500);
    const looks = async (width: number) => {
      const { x, width: wide } = (await words(page).boundingBox())!;
      expect(x + wide).toBeLessThan(width);
      await check(page, `${ui}-thanks-${language}-${width}`);
    };
    await looks(860);
    await onPhone(page, { width: 320, height: 700 }, () => looks(320));
  }
});
