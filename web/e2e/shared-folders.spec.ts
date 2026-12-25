import type { Page } from '@playwright/test';
import { conversations, crowd, LOOKS, rivals, shop } from './atWork';
import { check, movedMeanwhile } from './checks';
import { call, expect, open, openView, speak, test, type Repo, type World } from './world';

const FOLDERS = ['web/src/features/board', 'web/src/features/files', 'web/src/logic', 'web/src/lib', 'crates/domain/src', 'crates/engine/src/git', 'crates/engine/src/github', 'crates/app/src', 'docs/adr', 'docs/plans'];
const FILES = [...Array.from({ length: 196 }, (_, at) => `${FOLDERS[at % FOLDERS.length]}/file-${at}.ts`), 'src/sort.ts', 'src/list.ts', 'README.md', 'scripts/deep/check.sh'];

function fill(world: World, repo: Repo) {
  rivals(world, repo);
  crowd(world, repo, FILES);
}

const files = (page: Page) => page.getByRole('region', { name: 'Files' });
const folder = (page: Page, name: string) => page.locator('.shared-folder').filter({ has: page.getByRole('button', { name, exact: true }) });
const boxes = (page: Page) => files(page).locator('.shared-thing');

async function arrange(page: Page) {
  await page.getByRole('group', { name: 'How they are shown' }).getByRole('button', { name: 'Map' }).click();
  await page.locator('.talk-map__bar').getByRole('group').first().getByRole('button').nth(1).click();
  await expect(boxes(page).first()).toBeVisible();
}

test('two hundred shared files fit into a window, folder by folder', async ({ page, world }) => {
  await conversations(page, world, (repo) => fill(world, repo));
  await page.setViewportSize({ width: 1360, height: 860 });
  await arrange(page);
  await expect(files(page).getByRole('heading')).toHaveText('Files 200');
  expect(await boxes(page).count()).toBeLessThanOrEqual(10);
  // A single file is written as before.
  await expect(files(page)).toContainText('README.md');
  await expect(files(page)).toContainText('scripts/deep/check.sh');
  const [area, part] = await Promise.all([page.locator('.talk-map__area').boundingBox(), files(page).boundingBox()]);
  expect(part!.height).toBeLessThanOrEqual(area!.height);

  // What conversations clash on is named, although its folder is folded.
  const src = folder(page, 'src');
  await expect(src).toContainText('2 files, 5 conversations');
  await expect(src).toContainText('In each other’s way on 1:');
  await expect(src).toContainText('sort.ts');
  await expect(page.locator('.map-lines [data-line=clash]')).toHaveCount(2);
});

test('a folder unfolds where it is, stays like that, and all fold at once', async ({ page, world }) => {
  await conversations(page, world, (repo) => fill(world, repo));
  await page.setViewportSize({ width: 1360, height: 860 });
  await arrange(page);
  const lines = page.locator('.map-lines > g');
  const before = await lines.count();
  const shut = await boxes(page).count();
  const fold = page.getByRole('button', { name: 'Unfold src', exact: true });
  await fold.focus();
  await page.keyboard.press('Enter');
  const close = page.getByRole('button', { name: 'Fold src', exact: true });
  await expect(close).toBeFocused();
  await expect(close).toHaveAttribute('aria-expanded', 'true');
  await expect(files(page).getByRole('list', { name: 'src' }).getByRole('listitem')).toHaveCount(2);
  // The folder had one line for each conversation. Now every file has its own.
  await expect.poll(() => lines.count()).toBeGreaterThan(before);
  await expect(page.locator('[data-box="file src/sort.ts"]')).toContainText('In each other’s way');

  // Folders in it can be unfolded again. A long one shows its beginning and has a window for the rest.
  const crates = folder(page, 'crates');
  await crates.getByRole('button', { name: 'Unfold crates' }).click();
  await page.getByRole('button', { name: 'Unfold crates/engine/src' }).click();
  await expect(page.getByRole('button', { name: 'Unfold crates/engine/src/github' })).toBeVisible();
  await page.reload();
  await openView(page, 'Board');
  await expect(page.getByRole('button', { name: 'Fold crates/engine/src', exact: true })).toBeVisible();
  await files(page).getByRole('button', { name: 'Fold all folders' }).click();
  await expect(boxes(page)).toHaveCount(shut);
  await expect(files(page).getByRole('button', { name: 'Fold all folders' })).toHaveCount(0);
});

test('nothing moves while the board looks again', async ({ page, world }) => {
  await conversations(page, world, (repo) => fill(world, repo));
  await arrange(page);
  await page.getByRole('button', { name: 'Unfold src', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Fold src', exact: true })).toBeVisible();
  expect(await movedMeanwhile(page, files(page), '/work')).toBe(0);
});

test('the window of a folder finds a file and leads to its change', async ({ page, world }) => {
  await conversations(page, world, (repo) => {
    fill(world, repo);
    repo.write('src/list.ts', 'export const list = 2;\n');
  });
  await arrange(page);
  await folder(page, 'src').getByRole('button', { name: 'src', exact: true }).click();
  const window = page.getByRole('dialog', { name: 'src' });
  await expect(window.getByRole('listitem')).toHaveCount(2);
  // First the one that needs somebody.
  await expect(window.getByRole('listitem').first()).toContainText('sort.ts');
  await expect(window.getByRole('listitem').first()).toContainText('In each other’s way');
  await expect(window.getByRole('listitem').first()).toContainText('Group the customers');
  await window.getByRole('searchbox').fill('nothing like it');
  await expect(window).toContainText('No file has this in its name.');
  await window.getByRole('searchbox').fill('list');
  await window.getByRole('button', { name: 'list.ts' }).click();
  await expect(window).toHaveCount(0);
  await expect(page.getByText('export const list = 2;')).toBeVisible();

  // What is committed already is found in the history of the file.
  await openView(page, 'Board');
  await folder(page, 'src').getByRole('button', { name: 'src', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'sort.ts' }).click();
  await expect(page.getByRole('dialog')).toContainText('feat: sort customers by name');
});

for (const { language, scheme, width } of LOOKS) {
  test(`the map with folders looks right: ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const repo = shop(world);
    fill(world, repo);
    await open(page, world, [repo]);
    const { projects } = await call(page, 'GET', '/projects');
    await call(page, 'POST', `/projects/${projects[0].id}/board/scan`, {});
    await page.evaluate((project) => {
      localStorage.setItem(`owo-board-part:${project}`, 'talks');
      localStorage.setItem('owo-board-map', 'shared');
    }, projects[0].id);
    await speak(page, language);
    await page.setViewportSize({ width, height: 860 });
    await openView(page, language === 'zh-CN' ? '看板' : 'Board');
    await page.locator('.actors__ways').getByRole('button').nth(2).click();
    const name = `${ui}-shared-${language}-${scheme}-${width}`;
    await expect(page.locator('.shared-folder').first()).toBeVisible();
    await page.locator('.shared-folder').first().scrollIntoViewIfNeeded();
    await check(page, `${name}-folded`);
    await page.locator('.shared-folder__fold').first().click();
    await check(page, `${name}-open`);
    await page.locator('.shared-folder__name').first().click();
    await expect(page.getByRole('dialog')).toBeVisible();
    await check(page, `${name}-window`);
  });
}
