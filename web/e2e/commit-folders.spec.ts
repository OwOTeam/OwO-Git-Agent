import type { Page } from '@playwright/test';
import { check } from './checks';
import { expect, open, openView, speak, test, type World } from './world';

const FILES = 'Files in this commit';
const list = (page: Page) => page.getByRole('list', { name: FILES });
const tree = (page: Page) => page.getByRole('tree', { name: FILES });
const row = (page: Page, name: string | RegExp) => tree(page).getByRole('treeitem', { name });
const names = (page: Page) =>
  tree(page).getByRole('treeitem').evaluateAll((rows) => rows.map((each) => each.querySelector('.tree-row__name')!.textContent));

/** The last commit adds, changes, deletes and renames files in several folders. */
function shop(world: World, name = 'shop') {
  const repo = world.repo(name);
  repo.write('src/main/java/App.java', 'class App {}\n');
  repo.write('src/main/java/util/Old.java', 'class Old {}\n');
  repo.write('docs/guide.md', '# Guide\n\nThis page says how to start.\n');
  repo.write('README.md', '# Shop\n');
  repo.commit('feat: start');
  repo.write('src/main/java/App.java', 'class App { int size; }\n');
  repo.write('src/main/java/util/Text.java', 'class Text {}\n');
  repo.git('rm', '-q', 'src/main/java/util/Old.java');
  repo.git('mv', 'docs/guide.md', 'docs/start.md');
  repo.write('README.md', '# The shop\n');
  repo.commit('feat: move');
  return repo;
}

test('shows the files of a commit in their folders', async ({ page, world }) => {
  const repo = shop(world);
  const other = shop(world, 'other');
  await open(page, world, [repo, other]);
  await openView(page, 'History');
  // The list is still what comes first.
  await expect(list(page).getByRole('listitem')).toHaveCount(5);
  await expect(tree(page)).toHaveCount(0);
  await list(page).getByRole('button', { name: /Text\.java/ }).click();
  await expect(page.getByText('class Text {}')).toBeVisible();

  await page.getByRole('button', { name: 'Folders', exact: true }).click();
  await expect(list(page)).toHaveCount(0);
  // All folders are open. Those that hold nothing but a folder share a line.
  expect(await names(page)).toEqual(['docs', 'start.md', 'src/main/java', 'util', 'Old.java', 'Text.java', 'App.java', 'README.md']);
  await expect(row(page, /^src\/main\/java/).getByRole('img', { name: '3 changed files' })).toBeVisible();
  await expect(row(page, /^docs/).getByRole('img', { name: '1 changed file' })).toBeVisible();
  // The same file is still chosen, with the same mark and the same menu.
  await expect(row(page, /Text\.java/)).toHaveAttribute('aria-selected', 'true');
  await expect(row(page, /Text\.java/).locator('abbr')).toHaveText('A');
  await expect(row(page, /Old\.java/).locator('abbr')).toHaveText('D');
  await expect(row(page, /start\.md/).locator('abbr')).toHaveText('R');
  await expect(page.getByText('class Text {}')).toBeVisible();
  await row(page, /App\.java/).click({ button: 'right' });
  await expect(page.getByRole('menuitem', { name: 'Copy path' })).toBeVisible();
  await page.keyboard.press('Escape');
  await row(page, /App\.java/).click();
  await expect(page.getByText('class App { int size; }')).toBeVisible();

  // One folder, all of them, and back.
  await row(page, /^util/).click();
  await expect(row(page, /Text\.java/)).toHaveCount(0);
  await page.getByRole('button', { name: 'Fold all folders' }).last().click();
  expect(await names(page)).toEqual(['docs', 'src/main/java', 'README.md']);
  await page.getByRole('button', { name: 'Unfold all folders' }).click();
  await expect(tree(page).getByRole('treeitem')).toHaveCount(8);

  // The arrows do what they do in the tree of the project.
  await row(page, /App\.java/).click();
  await page.keyboard.press('ArrowLeft');
  await expect(row(page, /^src\/main\/java/)).toBeFocused();
  await page.keyboard.press('ArrowLeft');
  await expect(row(page, /^src\/main\/java/)).toHaveAttribute('aria-expanded', 'false');
  // The list finds what was chosen, and the folder opens for it again.
  await page.getByRole('button', { name: 'List', exact: true }).click();
  await expect(list(page).locator('[aria-current=true]')).toContainText('App.java');
  await page.getByRole('button', { name: 'Folders', exact: true }).click();
  await expect(row(page, /App\.java/)).toHaveAttribute('aria-selected', 'true');
  await row(page, /^docs/).focus();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(row(page, /start\.md/)).toHaveAttribute('aria-selected', 'true');

  // Remembered, for all projects.
  await page.reload();
  await page.getByRole('navigation').getByRole('button', { name: /^other/ }).click();
  await openView(page, 'History');
  await expect(tree(page).getByRole('treeitem')).toHaveCount(8);
});

test('tells a file from a folder that took its name', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('notes', 'one file\n');
  repo.commit('feat: start');
  repo.git('rm', '-q', 'notes');
  repo.write('notes/first.md', '# First\n');
  repo.commit('feat: a folder instead');
  await open(page, world, [repo]);
  await openView(page, 'History');
  await page.getByRole('button', { name: /feat: a folder instead/ }).first().click();
  await page.getByRole('button', { name: 'Folders', exact: true }).click();
  expect(await names(page)).toEqual(['notes', 'first.md', 'notes']);
  const [folder, inside, file] = [0, 1, 2].map((at) => tree(page).getByRole('treeitem').nth(at));
  await folder!.focus();
  await page.keyboard.press('ArrowDown');
  await expect(inside!).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(file!).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(file!).toHaveAttribute('aria-selected', 'true');
  await expect(folder!).toHaveAttribute('aria-selected', 'false');
  await expect(folder!).toHaveAttribute('aria-expanded', 'true');
  await page.keyboard.press('ArrowUp');
  await expect(inside!).toBeFocused();
});

test('a commit with very many files is drawn in parts', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('README.md', '# Shop\n');
  repo.commit('feat: start');
  for (let at = 0; at < 700; at++) repo.write(`bulk/${String(at).padStart(3, '0')}.txt`, 'x\n');
  repo.commit('feat: many files');
  await open(page, world, [repo]);
  await openView(page, 'History');
  await page.getByRole('button', { name: /feat: many files/ }).first().click();
  await page.getByRole('button', { name: 'Folders', exact: true }).click();
  await expect(tree(page).getByRole('treeitem')).toHaveCount(500);
  await page.getByRole('button', { name: 'Show more, 201 left' }).click();
  await expect(tree(page).getByRole('treeitem')).toHaveCount(701);
});

test('shows a comparison in folders as well', async ({ page, world }) => {
  const repo = shop(world);
  repo.git('branch', 'old', 'HEAD~1');
  await open(page, world, [repo]);
  await openView(page, 'Branches and backups');
  await page.getByRole('listitem').filter({ hasText: /^old/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Compare with main' }).click();
  const window = page.getByRole('dialog');
  await expect(window).toContainText('5 changed files');
  await window.getByRole('button', { name: 'Folders', exact: true }).click();
  await expect(tree(page).getByRole('treeitem')).toHaveCount(8);
  await row(page, /App\.java/).click();
  await expect(window.getByText('class App { int size; }')).toBeVisible();
});

test('folders look right in every language and width', async ({ page, world, ui }) => {
  test.slow();
  const repo = shop(world);
  repo.write('a-folder-with-a-very-long-name/another-one-that-does-not-fit-either/the-file-with-a-long-name.md', 'x\n');
  repo.write('src/web/index.html', '<p>x</p>\n');
  repo.commit('feat: long names');
  repo.git('reset', '-q', '--soft', 'HEAD~2');
  repo.commit('feat: everything');
  await open(page, world, [repo]);
  const words = {
    en: { view: 'History', folders: 'Folders', files: FILES, list: 'List' },
    'zh-CN': { view: '历史', folders: '文件夹', files: '这个提交包含的文件', list: '列表' },
    de: { view: 'Verlauf', folders: 'Ordner', files: 'Dateien in diesem Commit', list: 'Liste' },
  } as const;
  for (const [language, width, scheme] of [
    ['en', 1360, 'light'],
    ['de', 1360, 'dark'],
    ['zh-CN', 860, 'light'],
    ['de', 860, 'dark'],
    ['de', 320, 'light'],
    ['zh-CN', 320, 'dark'],
  ] as const) {
    const texts = words[language];
    await page.setViewportSize({ width, height: 860 });
    await page.emulateMedia({ colorScheme: scheme });
    await speak(page, language);
    await openView(page, texts.view);
    if (ui === 'glass' && width < 1024) await page.getByRole('button', { name: /feat: everything/ }).first().click();
    const folders = page.getByRole('button', { name: texts.folders, exact: true });
    await page.getByRole('button', { name: texts.list, exact: true }).click();
    await folders.scrollIntoViewIfNeeded();
    await check(page, `${ui}-commit-list-${language}-${width}`);
    await folders.click();
    await expect(page.getByRole('tree', { name: texts.files })).toBeVisible();
    await check(page, `${ui}-commit-folders-${language}-${width}`);
  }
});
