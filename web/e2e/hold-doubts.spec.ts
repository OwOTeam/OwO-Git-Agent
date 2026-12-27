import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { COMMIT, agree, begin, no, runs, shop, stopAll, withHooks, window } from './holds';
import { widths } from './phones';
import { expect, test } from './world';

test.beforeEach(({ world }) => withHooks(world));
test.afterEach(stopAll);

async function quit(page: Page) {
  await page.getByRole('button', { name: 'Settings', exact: true }).first().click();
  await page.getByRole('button', { name: 'Quit the service' }).click();
  return page.getByRole('alertdialog').or(page.getByRole('dialog', { name: 'Quit the service' }));
}

test('quitting says that an agent waits, and is a no for it', async ({ page, world }) => {
  const repo = await begin(page, world);
  const { told } = runs(world, repo, COMMIT);
  await expect(window(page)).toBeVisible();
  // Closing the window decides nothing, and the agent goes on waiting.
  await page.keyboard.press('Escape');
  await expect(window(page)).toBeHidden();
  const asked = await quit(page);
  await expect(asked).toContainText('1 Git command of an agent still waits for your answer. It will not run');
  await asked.getByRole('button', { name: 'Quit the service' }).click();
  const { decision, reason } = await told;
  expect(decision).toBe('deny');
  expect(reason).toContain('is being closed');
  expect(await world.endsWithin(20_000)).toBe(true);
  expect(repo.git('log', '--format=%s').trim()).toBe('feat: start');
});

test('quitting says nothing about agents if none waits', async ({ page, world }) => {
  await begin(page, world);
  const asked = await quit(page);
  await expect(asked).toContainText('Background checks stop');
  await expect(asked).not.toContainText('your answer');
});

test('one question shows both projects of a line', async ({ page, world }) => {
  const cafe = shop(world, 'cafe');
  const repo = await begin(page, world, [cafe]);
  const { told } = runs(world, repo, `${COMMIT} && git -C '${cafe.path}' commit -am 'fix: menu'`);
  await expect(window(page)).toBeVisible();
  const also = window(page).getByRole('region', { name: 'The same line also changes cafe:' });
  await expect(also).toContainText("commit -am 'fix: menu'");
  await expect(also).not.toContainText('fix: price');
  await agree(page).click();
  expect((await told).decision).toBe('allow');
  await expect(window(page)).toBeHidden();
  await expect(page.locator('dialog[open]')).toHaveCount(0);
});

test('says that nobody knows the folder, and why there is no preview', async ({ page, world }) => {
  const repo = await begin(page, world);
  const lost = runs(world, repo, 'git -C "$PLACE" push');
  await expect(window(page)).toContainText('In which folder part of this runs is only known when it runs.');
  await no(page).click();
  expect((await lost.told).decision).toBe('deny');
  await expect(window(page)).toBeHidden();

  const index = join(repo.path, '.git/index');
  const good = readFileSync(index);
  writeFileSync(index, 'broken');
  const failed = runs(world, repo, 'git reset --hard');
  await expect(window(page)).toContainText('No preview: trying it out did not work.');
  await expect(window(page)).toContainText('Reason: ');
  await agree(page).click();
  // There would be no backup, so the yes is not enough.
  const { decision, reason } = await failed.told;
  expect(decision).toBe('deny');
  expect(reason).toContain('backup');
  await expect(page.getByText('You agreed, but no backup could be made, so nothing was done in shop: Reset')).toBeVisible();
  // Git is not asked: it does not look again at a file of the same size that is
  // older than the index.
  expect(readFileSync(join(repo.path, 'a.txt'), 'utf8')).toBe('b\n');
  writeFileSync(index, good);
});

for (const [language, theme] of [
  ['en', 'light'],
  ['zh-CN', 'dark'],
  ['de', 'light'],
] as const) {
  test(`fits at every width: ${language} ${theme}`, async ({ page, world, ui }) => {
    const settings = join(world.folder, 'home/settings.json');
    const saved = JSON.parse(readFileSync(settings, 'utf8'));
    writeFileSync(settings, JSON.stringify({ ...saved, content: { ...saved.content, language, theme } }));
    const dialog = page.locator('dialog[open]');
    const shots = async (name: string) => {
      for (const width of widths([1360, 860, 320])) {
        await page.setViewportSize({ width, height: 860 });
        await settled(page);
        await check(page, `${ui}-hold-doubts-${language}-${theme}-${width}-${name}`);
      }
      await page.setViewportSize({ width: 1360, height: 860 });
    };
    const cafe = shop(world, 'cafe');
    const repo = await begin(page, world, [cafe]);
    const both = runs(world, repo, `${COMMIT} && git -C '${cafe.path}' commit -am 'fix: menu' && git -C '${cafe.path}' push origin main`);
    await expect(dialog).toBeVisible();
    await expect(dialog.getByRole('button', { disabled: true })).toHaveCount(0);
    await shots('both');
    both.stop();
    await expect(dialog).toHaveCount(0, { timeout: 10_000 });
    const index = join(repo.path, '.git/index');
    const good = readFileSync(index);
    writeFileSync(index, 'broken');
    const failed = runs(world, repo, 'git reset --hard; git -C "$PLACE" push');
    await expect(dialog).toBeVisible();
    await expect(dialog.getByRole('button', { disabled: true })).toHaveCount(0);
    await shots('failed');
    failed.stop();
    writeFileSync(index, good);
    await expect(dialog).toHaveCount(0, { timeout: 10_000 });
  });
}
