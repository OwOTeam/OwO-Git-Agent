import type { Page } from '@playwright/test';
import { copyFileSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { check } from './checks';
import { expect, open, test, type Repo, type World } from './world';

/** Made by 7-Zip and Info-ZIP. The versions before have the password `one`, those after `two`. */
const SAMPLES = join(import.meta.dirname, '../../crates/engine/tests/archives');

/** A project where an archive was replaced by another version. */
function replaced(world: World, before: string, after: string): Repo {
  const repo = world.repo('shop');
  copyFileSync(join(SAMPLES, before), join(repo.path, 'pack.7z'));
  repo.commit('first');
  copyFileSync(join(SAMPLES, after), join(repo.path, 'pack.7z'));
  return repo;
}

const files = (page: Page) => page.getByRole('list', { name: 'Files in the archive' });
const entry = (page: Page, name: string) => files(page).getByRole('button', { name });

test('shows what changed in an archive, down to the lines of a file', async ({ page, world, ui }) => {
  const repo = replaced(world, 'before.7z', 'after.7z');
  await open(page, world, [repo]);
  await expect(files(page).getByRole('listitem')).toHaveCount(5);
  await expect(entry(page, 'notes.txt')).toContainText('changed');
  await expect(entry(page, 'new.md')).toContainText('new');
  await expect(entry(page, 'old.md')).toContainText('gone');
  await expect(entry(page, 'lib/main.rs')).toContainText('Was src/main.rs');
  await expect(page.getByRole('status').filter({ hasText: '5 changes · 6 files' })).toBeVisible();
  await check(page, `${ui}-archive`);
  await page.getByRole('button', { name: 'All files' }).click();
  await expect(entry(page, '说明.txt')).toBeVisible();

  await entry(page, 'notes.txt').click();
  const diff = page.locator('.diff');
  await expect(diff).toContainText('-two');
  await expect(diff).toContainText('+2');
  await check(page, `${ui}-archive-text`);
  await page.getByRole('button', { name: 'All files' }).click();

  // Pictures are compared like any other picture of the project.
  await entry(page, 'logo.png').click();
  await expect(page.getByRole('figure')).toHaveCount(2);
  await page.getByRole('button', { name: 'All files' }).click();
  await entry(page, 'main.rs').click();
  await expect(diff.locator('.code-keyword')).toHaveText('fn');
  // Nothing was unpacked into the project.
  expect(readdirSync(repo.path).sort()).toEqual(['.git', 'pack.7z']);
});

test('asks for the password of each version, and keeps it to itself', async ({ page, world, ui }) => {
  await open(page, world, [replaced(world, 'before-names.7z', 'after-names.7z')]);
  await expect(page.getByText('even the names are locked')).toBeVisible();
  await check(page, `${ui}-archive-password`);
  const unlock = async (label: string, password: string) => {
    // The hint below the field is a part of its name.
    await page.getByLabel(new RegExp(`^${label} ?Only used`)).fill(password);
    await page.keyboard.press('Enter');
  };
  await unlock('Password', 'three');
  await expect(page.getByRole('alert')).toContainText('does not fit');
  await unlock('Password', 'one');
  // It opens the version before, so only the other one is missing.
  await unlock('Password of the version after', 'two');
  await expect(entry(page, 'notes.txt')).toContainText('changed');
  await entry(page, 'notes.txt').click();
  await expect(page.locator('.diff')).toContainText('+2');

  const kept = await page.evaluate(() => JSON.stringify([{ ...localStorage }, { ...sessionStorage }, document.cookie]));
  expect(kept).not.toContain('three');
  const logs = join(world.folder, 'home/logs');
  const log = readdirSync(logs)
    .map((name) => readFileSync(join(logs, name), 'utf8'))
    .join('');
  expect(log).toContain('archive');
  expect(log).not.toMatch(/three|x-archive-password/);
});

test('an archive can be looked into from the tree of files', async ({ page, world }) => {
  const repo = world.repo('shop');
  copyFileSync(join(SAMPLES, 'aes.zip'), join(repo.path, 'pack.zip'));
  repo.commit('first');
  await open(page, world, [repo]);
  await page.getByRole('treeitem', { name: 'pack.zip' }).click();
  // The names are not locked in here.
  await expect(files(page).getByRole('listitem')).toHaveCount(5);
  await expect(page.getByRole('status').filter({ hasText: /^5 files$/ })).toBeVisible();
  await page.getByLabel(/^Password/).fill('one');
  await page.getByRole('button', { name: 'Open', exact: true }).click();
  await expect(page.getByLabel(/^Password/)).toHaveCount(0);
  await entry(page, 'notes.txt').click();
  await expect(page.locator('.diff')).toContainText('three');
  await expect(page.locator('.diff .line--added, .diff .added')).toHaveCount(0);
});
