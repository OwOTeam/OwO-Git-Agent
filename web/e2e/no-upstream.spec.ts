import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import type { InterfaceId } from '../src/api/types';
import { agree, call, expect, open, openView, test, type Repo, type World } from './world';

const NO_REMOTE = 'No remote yet. Create or add one on the GitHub page';
const NO_UPSTREAM = 'This branch has never been pushed. Push it first';
const ACTIONS = ['Fetch', 'Pull', 'Push'] as const;
const toolbar = (page: Page) => page.locator('[data-tour=sync]');
const menu = (page: Page) => page.getByRole('menu');
const item = (page: Page, name: string) => menu(page).getByRole('menuitem', { name, exact: true });

async function actions(page: Page, ui: InterfaceId) {
  if (ui === 'glass') await toolbar(page).getByRole('button', { name: 'More ways to sync' }).click();
  const action = (name: string) => ui === 'glass' ? item(page, name) : toolbar(page).getByRole('button', { name, exact: true });
  return [action('Fetch'), action('Pull'), action('Push')] as const;
}

async function unavailable(button: Locator, reason: string) {
  await expect(button).toBeDisabled();
  await expect(button).toHaveAttribute('title', reason);
  await expect(button).toHaveAccessibleDescription(reason);
}

function project(world: World, name: string) {
  const repo = world.repo(name);
  repo.write('README.md', 'First line\n');
  repo.commit('feat: start');
  return repo;
}

function addRemote(world: World, repo: Repo) {
  const remote = join(world.folder, 'remote.git');
  repo.git('init', '-q', '--bare', '-b', 'main', remote);
  repo.git('remote', 'add', 'origin', remote);
  return remote;
}

test('without a remote, every sync action explains why and local commits still work', async ({ page, world, ui }) => {
  const repo = project(world, 'shop');
  repo.write('README.md', 'Another line\n');
  repo.git('add', 'README.md');
  await open(page, world, [repo]);
  const sent: string[] = [];
  page.on('request', (request) => {
    if (request.method() === 'POST' && /\/(fetch|pull|push|forecast)$/.test(request.url())) sent.push(request.url());
  });

  const mainFetch = toolbar(page).getByRole('button', { name: 'Fetch', exact: true });
  await unavailable(mainFetch, NO_REMOTE);
  const [fetch, pull, push] = await actions(page, ui);
  for (const button of [fetch, pull, push]) await unavailable(button, NO_REMOTE);

  if (ui === 'glass') {
    await expect(fetch).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await expect(pull).toBeFocused();
  } else {
    await fetch.focus();
    await page.keyboard.press('Tab');
    await expect(pull).toBeFocused();
  }
  await pull.hover();
  await page.keyboard.press('Enter');
  await push.click({ force: true });
  if (ui === 'glass') await page.keyboard.press('Escape');

  const row = page.getByRole('navigation').getByRole('listitem').filter({ hasText: 'shop' }).first();
  await expect(async () => {
    if (await menu(page).isVisible()) await page.keyboard.press('Escape');
    await row.click({ button: 'right' });
    await expect(item(page, 'Fetch')).toHaveAccessibleDescription(NO_REMOTE, { timeout: 500 });
  }).toPass({ timeout: 10_000 });
  for (const name of ACTIONS) await unavailable(item(page, name), NO_REMOTE);
  await item(page, 'Fetch').focus();
  await page.keyboard.press('ArrowDown');
  await expect(item(page, 'Pull')).toBeFocused();
  await page.keyboard.press('Space');
  await expect(menu(page)).toBeVisible();
  await page.keyboard.press('Escape');

  await openView(page, 'Branches and backups');
  const current = page.locator('main').getByRole('listitem').filter({ hasText: /^\s*main/ }).first();
  await current.click({ button: 'right' });
  for (const name of ACTIONS) await unavailable(item(page, name), NO_REMOTE);
  await page.keyboard.press('Escape');
  expect(sent).toEqual([]);

  await openView(page, 'Changes');
  await page.getByLabel('Commit message').fill('feat: local edit');
  await page.getByRole('button', { name: 'Commit 1 file' }).click();
  await expect.poll(() => repo.git('log', '-1', '--format=%s')).toBe('feat: local edit');
});

test('the first push sets the upstream and enables pull', async ({ page, world, ui }) => {
  const repo = project(world, 'shop');
  const remote = addRemote(world, repo);
  await open(page, world, [repo]);
  const [fetch, pull, push] = await actions(page, ui);
  await unavailable(pull, NO_UPSTREAM);
  await expect(fetch).toBeEnabled();
  await expect(push).toBeEnabled();
  await push.click();
  await agree(page, 'Push');
  await expect.poll(() => repo.git('for-each-ref', '--format=%(upstream:short)', 'refs/heads/main')).toBe('origin/main');
  expect(repo.git('--git-dir', remote, 'rev-parse', 'main')).toBe(repo.git('rev-parse', 'HEAD'));

  if (ui === 'glass') await expect(page.locator('.title .branch')).toContainText('main → origin/main');
  const [, readyToPull] = await actions(page, ui);
  await expect(readyToPull).toBeEnabled();
  await expect(readyToPull).toHaveAccessibleDescription('');
});

test('a deleted upstream is named and can be recreated by pushing', async ({ page, world, ui }) => {
  const repo = project(world, 'shop');
  const remote = addRemote(world, repo);
  repo.git('switch', '-q', '-c', 'topic');
  repo.git('push', '-q', '-u', 'origin', 'topic');
  repo.git('--git-dir', remote, 'update-ref', '-d', 'refs/heads/topic');
  repo.git('fetch', '-q', '--prune', 'origin');
  await open(page, world, [repo]);

  const [fetch, pull, push] = await actions(page, ui);
  await unavailable(pull, 'Remote branch origin/topic was deleted');
  await expect(fetch).toBeEnabled();
  await expect(push).toBeEnabled();
  await push.click();
  await expect(page.getByRole('dialog')).toContainText('Goes to the branch topic at');
  await agree(page, 'Push');
  await expect.poll(() => repo.git('ls-remote', 'origin', 'refs/heads/topic')).toContain(repo.git('rev-parse', 'HEAD'));
  if (ui === 'glass') await expect(page.locator('.title .branch')).toContainText('topic → origin/topic');
  const [, readyToPull] = await actions(page, ui);
  await expect(readyToPull).toBeEnabled();
});

test('a detached HEAD can fetch and explains why it cannot pull or push', async ({ page, world, ui }) => {
  const repo = project(world, 'shop');
  addRemote(world, repo);
  repo.git('switch', '-q', '--detach');
  await open(page, world, [repo]);
  const [fetch, pull, push] = await actions(page, ui);
  const reason = 'You are on a detached HEAD. Switch to a branch first';
  await unavailable(pull, reason);
  await unavailable(push, reason);
  await expect(fetch).toBeEnabled();
});

test('the worktree menu reads its own branch upstream', async ({ page, world }) => {
  const repo = project(world, 'shop');
  addRemote(world, repo);
  repo.git('push', '-q', '-u', 'origin', 'main');
  repo.git('worktree', 'add', '-q', '-b', 'topic', join(world.projects, 'shop-topic'));
  await open(page, world, [repo]);
  const tree = page.getByRole('navigation').getByRole('button', { name: 'topic', exact: true });
  await tree.click({ button: 'right' });
  await unavailable(item(page, 'Pull'), NO_UPSTREAM);
  await expect(item(page, 'Fetch')).toBeEnabled();
  await expect(item(page, 'Push')).toBeEnabled();
});

test('fetch all skips projects without remotes and is disabled when none has a remote', async ({ page, world }) => {
  const local = project(world, 'local');
  await open(page, world, [local]);
  const group = page.getByRole('navigation').getByRole('button', { name: /^projects(?: \d+)?$/ });
  const fetchAll = item(page, 'Fetch all projects in it');
  await expect(async () => {
    if (await menu(page).isVisible()) await page.keyboard.press('Escape');
    await group.click({ button: 'right' });
    await expect(fetchAll).toHaveAccessibleDescription('None of these projects has a remote', { timeout: 500 });
  }).toPass({ timeout: 10_000 });
  await expect(fetchAll).toBeDisabled();
  await page.keyboard.press('Escape');

  addRemote(world, local);
  const alone = project(world, 'alone');
  await call(page, 'POST', '/projects', { paths: [alone.path] });
  await page.reload();
  await expect(async () => {
    if (await menu(page).isVisible()) await page.keyboard.press('Escape');
    await group.click({ button: 'right' });
    await expect(fetchAll).toBeEnabled({ timeout: 500 });
  }).toPass({ timeout: 10_000 });
  await fetchAll.click();
  await expect(page.getByText('Fetched 1 project', { exact: true })).toBeVisible();
});
