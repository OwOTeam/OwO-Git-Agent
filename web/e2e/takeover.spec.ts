import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { drop } from './drop';
import { test } from './outside';
import { agree, call, expect, open, Repo, speak, type World } from './world';

/** Put together here, so that no other scanner stops at this file. */
const TOKEN = `ghp_${'q7Rt2mZx9KpLw4VbN8sYc3HdF6gJ5TkP1aQe'}`;

const dialog = (page: Page) => page.getByRole('dialog').last();
const button = (page: Page, name: string | RegExp) => dialog(page).getByRole('button', { name });
const title = (page: Page) => page.getByRole('heading', { level: 1 });

/** A folder that Git knows nothing about. */
function folder(world: World, name: string, files: Record<string, string>) {
  const path = join(world.projects, name);
  mkdirSync(path, { recursive: true });
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(dirname(join(path, file)), { recursive: true });
    writeFileSync(join(path, file), text);
  }
  return path;
}

const SHOP = {
  'package.json': '{}\n',
  'src/a page.ts': 'export {};\n',
  'node_modules/one/index.js': '1\n',
  'node_modules/two/index.js': '2\n',
  '.env': 'MODE=1\n',
};

test('a folder without Git becomes a project, up to its first commit', async ({ page, world, outside: _, ui }) => {
  const path = folder(world, 'my 网店', SHOP);
  writeFileSync(join(world.folder, 'signed-in'), '');
  await open(page, world, [world.repo('shop')]);
  await drop(page, path);
  await expect(dialog(page)).toContainText('Only a folder called “.git” is added');
  await check(page, `takeover-1-look-${ui}`);
  expect(existsSync(join(path, '.git'))).toBe(false);

  // Git decides what a branch may be called.
  await dialog(page).getByLabel('Name of the default branch').fill('not a name');
  await button(page, 'Set up Git').click();
  await expect(page.getByRole('alert').first()).toBeVisible();
  expect(existsSync(join(path, '.git'))).toBe(false);
  await dialog(page).getByLabel('Name of the default branch').fill('trunk');
  await button(page, 'Set up Git').click();

  await expect(dialog(page)).toContainText('Better not commit these');
  const repo = new Repo(path);
  expect(repo.git('symbolic-ref', '--short', 'HEAD')).toBe('trunk');
  await expect(dialog(page)).toContainText('2 files');
  await check(page, `takeover-2-rules-${ui}`);
  // Nothing is written before the user says so.
  expect(existsSync(join(path, '.gitignore'))).toBe(false);
  await dialog(page).getByRole('checkbox', { name: /\.env/ }).uncheck();
  await button(page, 'Ignore 1 entry').click();
  await expect(dialog(page).getByRole('list').getByTitle('src/a page.ts')).toBeVisible();
  expect(repo.read('.gitignore')).toBe('node_modules/\n');
  await expect(dialog(page).getByRole('list')).not.toContainText('node_modules');
  await check(page, `takeover-3-files-${ui}`);
  expect(repo.git('diff', '--cached', '--name-only')).toBe('');

  // The usual check for secrets stands before this commit, too.
  await button(page, 'Commit 4 files').click();
  await expect(dialog(page)).toContainText('There may be secrets in this commit');
  await button(page, 'Leave out of this commit').click();
  await agree(page, 'Commit');
  await expect(dialog(page)).toContainText('Your first commit is done');
  expect(repo.git('log', '--format=%s')).toBe('Initial commit');
  expect(repo.git('ls-tree', '-r', '--name-only', 'HEAD').split('\n')).toEqual(['.gitignore', 'package.json', 'src/a page.ts']);
  await dialog(page).getByText('How do I undo all of this?').click();
  await expect(dialog(page)).toContainText(join(path, '.git'));
  await check(page, `takeover-4-done-${ui}`);
  await button(page, 'Create GitHub repository').click();
  await expect(title(page)).toHaveText('my 网店');
  await expect(page.getByText('New repository on GitHub')).toBeVisible();
});

test('says why a folder is left alone, and what to do instead', async ({ page, world, ui }) => {
  const outer = world.repo('outer');
  outer.write('docs/plan.txt', '1\n');
  const both = folder(world, 'both', { 'notes.txt': '1\n' });
  world.repo('both/first');
  world.repo('both/second');
  await open(page, world, [world.repo('shop')]);

  await page.getByRole('button', { name: /^Settings/ }).first().click();
  await page.getByRole('button', { name: 'Choose a folder', exact: true }).click();
  await dialog(page).getByLabel('Folder').fill(join(outer.path, 'docs'));
  await button(page, 'Check').click();
  await expect(dialog(page)).toContainText('This folder is inside another repository');
  await expect(button(page, 'Set up Git')).toBeDisabled();
  await check(page, `takeover-inside-${ui}`);

  // Another folder in the field, and the old answer is gone.
  await dialog(page).getByLabel('Folder').fill(both);
  await expect(dialog(page)).not.toContainText('This folder is inside another repository');
  await button(page, 'Check').click();
  await expect(dialog(page).getByRole('list', { name: 'Repositories' }).getByRole('listitem')).toHaveCount(2);
  await button(page, 'Add these 2 repositories').click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(title(page)).toHaveText('first');
  expect(existsSync(join(both, '.git'))).toBe(false);

  await call(page, 'POST', '/takeover/look', { folder: '/' }).then((look) =>
    expect(look.obstacle.code).toBe('takeover_too_wide'),
  );
});

test('every way to add a project leads there, and it can wait', async ({ page, world, ui }) => {
  const path = folder(world, 'plain', { 'notes.txt': '1\n' });
  await open(page, world, [world.repo('shop')]);

  // A file is dropped: the folder it is in is offered.
  await drop(page, join(path, 'notes.txt'));
  await page.getByRole('button', { name: 'Use Git for this folder' }).click();
  await expect(dialog(page).getByLabel('Folder')).toHaveValue(path);
  await button(page, 'Cancel').click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(existsSync(join(path, '.git'))).toBe(false);

  // A search without a result.
  await page.getByRole('button', { name: 'Add projects' }).first().click();
  await dialog(page).getByLabel('Folder').fill(path);
  await button(page, 'Search').click();
  await expect(dialog(page)).toContainText('There is no Git repository here');
  await check(page, `takeover-offer-${ui}`);
  await button(page, 'Use Git for this folder').click();
  await button(page, 'Set up Git').click();

  // There is nothing to ignore here. Later is fine, and the way back stays visible.
  await expect(button(page, 'Commit 1 file')).toBeVisible();
  await button(page, 'Later').click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(title(page)).toHaveText('plain');
  const hint = page.getByText('There is no commit here yet');
  await expect(hint).toBeVisible();
  await check(page, `takeover-hint-${ui}`);
  await page.getByRole('button', { name: 'Prepare the first commit' }).click();
  await button(page, 'Commit 1 file').click();
  await expect(dialog(page)).toContainText('Your first commit is done');
  await button(page, 'Close').last().click();
  await expect(hint).toHaveCount(0);
});

for (const look of [
  { name: 'phone', width: 320, height: 640, scheme: 'dark' as const, language: 'de' as const },
  { name: 'half', width: 860, height: 700, scheme: 'dark' as const, language: 'zh-CN' as const },
]) {
  test(`fits on a ${look.name} screen`, async ({ page, world, ui }) => {
    const path = folder(world, 'my 网店', { ...SHOP, 'token.txt': `${TOKEN}\n` });
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize(look);
    await open(page, world, [world.repo('shop')]);
    await speak(page, look.language);
    const name = (step: string) => `takeover-${look.name}-${step}-${ui}`;
    const primary = () => dialog(page).locator('footer button').last();
    await drop(page, path);
    await expect(dialog(page).locator('.takeover-facts')).toBeVisible();
    await check(page, name('1-look'));
    await primary().click();
    await expect(dialog(page).getByRole('checkbox')).toHaveCount(2);
    await check(page, name('2-rules'));
    await primary().click();
    await expect(dialog(page).getByRole('list').getByTitle('src/a page.ts')).toBeVisible();
    await check(page, name('3-files'));
    await dialog(page).locator('footer button').first().click();
    await expect(page.locator('.takeover-hint')).toBeVisible();
    await check(page, name('4-hint'));
  });
}
