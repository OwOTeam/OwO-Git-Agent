import type { Page } from '@playwright/test';
import own from '../package.json' with { type: 'json' };
import { check, settled } from './checks';
import { test } from './outside';
import { onPhone, widths } from './phones';
import { call, expect, open, speak, type World } from './world';

const edition = (page: Page) => page.getByRole('dialog', { name: 'OwO! Git Agent (Community)' });
function small(world: World) {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: begin');
  return repo;
}
const start = (page: Page) => page.evaluate(() => sessionStorage.removeItem('owo-edition-seen'));

test.describe('at the start', () => {
  test.use({ tellsEdition: true });

  test('says each time which edition it is, before anything else', async ({ page, world, ui }) => {
    await open(page, world, []);
    await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), guide_done: false });
    await page.reload();
    await expect(edition(page)).toContainText('not for commercial use');
    await expect(edition(page).getByRole('link', { name: 'support@owoblog.com' })).toHaveAttribute('href', 'mailto:support@owoblog.com');
    const close = edition(page).getByRole('button', { name: 'Got it' });
    await expect(close).toBeFocused();
    await settled(page);
    await check(page, `${ui}-edition`);
    // Nothing else comes up on top of it.
    await expect(page.getByRole('dialog')).toHaveCount(1);
    await page.keyboard.press('Enter');
    await expect(page.getByRole('dialog', { name: 'Welcome to OwO! Git Agent' })).toBeVisible();

    // A page that is only loaded again is the same start, a new window is not.
    await page.reload();
    await expect(page.getByRole('dialog', { name: 'Welcome to OwO! Git Agent' })).toBeVisible();
    await start(page);
    await page.reload();
    await expect(edition(page)).toBeVisible();
  });

  test('comes before the question about the logo', async ({ page, world }) => {
    const repo = small(world);
    for (const [name, colour] of Object.entries({ logo: 'teal', favicon: 'orange' })) {
      const box = `<rect width="10" height="10" fill="${colour}"/>`;
      repo.write(`web/${name}.svg`, `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">${box}</svg>`);
    }
    repo.commit('feat: logos');
    const known = page.waitForResponse((response) => response.url().endsWith('/logo'));
    await open(page, world, [repo]);
    await known;
    await expect(edition(page)).toBeVisible();
    await expect(edition(page)).toHaveAccessibleDescription(/not for commercial use/);
    await expect(page.locator('dialog[open]')).toHaveCount(1);
    await edition(page).getByRole('button', { name: 'Got it' }).click();
    await expect(page.getByRole('dialog', { name: 'Which one is the logo of shop?' })).toBeVisible();
  });

  for (const language of ['zh-CN', 'de'] as const) {
    test(`fits everywhere in ${language}`, async ({ page, world, ui }) => {
      const repo = small(world);
      await open(page, world, []);
      await page.getByRole('button', { name: 'Got it' }).click();
      await call(page, 'POST', '/projects', { paths: [repo.path] });
      await speak(page, language);
      for (const width of widths([320, 1360])) {
        await page.setViewportSize({ width, height: 860 });
        await start(page);
        await page.reload();
        await expect(edition(page)).toBeVisible();
        await settled(page);
        await check(page, `${ui}-edition-${language}-${width}`);
      }
    });
  }
});

test('a window that had an older version says what is new', async ({ page, world, ui }) => {
  const repo = small(world);
  const done = page.getByRole('dialog', { name: 'The update worked!' });
  await open(page, world, [repo]);
  // The first time, nothing is new.
  await expect.poll(() => page.evaluate(() => localStorage.getItem('owo-last-version'))).toBe(own.version);
  await expect(done).toHaveCount(0);

  await page.evaluate(() => localStorage.setItem('owo-last-version', '0.9.0'));
  await page.reload();
  await expect(done.getByText(`Updated to ${own.version}`)).toBeVisible();
  // The change log is in the program, and only the part in this language is shown.
  await expect(done.getByRole('listitem').first()).toBeVisible();
  await expect(done).not.toContainText(/[\u4e00-\u9fff]/);
  await settled(page);
  await check(page, `${ui}-updated`);
  // Now it is longer than the window.
  await page.setViewportSize({ width: 1024, height: 420 });
  await check(page, `${ui}-updated-low`);
  // It stays new until somebody has closed the window about it.
  await page.reload();
  await expect(done).toBeVisible();
  await done.getByRole('button', { name: 'Start' }).click();
  await expect(done).toHaveCount(0);
  await page.reload();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('shop');
  await expect(done).toHaveCount(0);

  await speak(page, 'zh-CN');
  await onPhone(page, { width: 320, height: 860 }, async () => {
    await page.evaluate(() => localStorage.setItem('owo-last-version', '0.9.0'));
    await page.reload();
    const chinese = page.getByRole('dialog', { name: '更新成功！' });
    await expect(chinese.getByRole('listitem').first()).toBeVisible();
    await expect(chinese).not.toContainText('English summary');
    await settled(page);
    await check(page, `${ui}-updated-zh-CN-320`);
  });
});
