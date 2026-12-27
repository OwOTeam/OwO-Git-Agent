import type { Page } from '@playwright/test';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Project } from '../src/api/types';
import { check } from './checks';
import { drop } from './drop';
import { PLACE, used } from './samples-submodules';
import { call, expect, open, test } from './world';

test.use({ asksOnAdd: true });

const dialog = (page: Page) => page.getByRole('dialog');
const button = (page: Page, name: string) => dialog(page).getByRole('button', { name, exact: true });
const projects = async (page: Page): Promise<Project[]> => (await call(page, 'GET', '/projects')).projects;
const find = async (page: Page, name: string) => (await projects(page)).find((one) => one.name === name)!;

async function addFolder(page: Page, path: string, count = 1) {
  await dialog(page).getByRole('textbox', { name: 'Folder' }).fill(path);
  await page.keyboard.press('Enter');
  await button(page, count === 1 ? 'Add 1 project' : `Add ${count} projects`).click();
}

test('a project is added before the question, and pressing Enter puts off the choice', async ({ page, world, ui }) => {
  const shop = world.repo('shop');
  await open(page, world, []);
  await page.getByRole('main').getByRole('button', { name: 'Add projects' }).click();
  await addFolder(page, shop.path);
  await expect(button(page, 'Later')).toBeFocused();
  await expect(dialog(page)).toHaveCount(1);
  await expect(dialog(page)).toContainText('shop');
  await expect(dialog(page)).toContainText('Settings → Permissions');
  expect((await find(page, 'shop')).ai_policy).toBe('ask');
  await check(page, `${ui}-consent-added-one`);
  await page.keyboard.press('Enter');
  await expect(dialog(page)).toHaveCount(0);
  expect((await find(page, 'shop')).ai_policy).toBe('ask');

  // A repeated drop, followed by a new clone. Only the latter should ask.
  const copy = join(world.projects, 'copy');
  shop.git('clone', '-q', '.', copy);
  await drop(page, shop.path);
  await expect(page.getByText('“shop” is on the list already')).toBeVisible();
  await drop(page, copy);
  await expect(dialog(page)).toContainText('copy');
  await button(page, 'Allow for this project').click();
  await expect(dialog(page)).toHaveCount(0);
  expect(await find(page, 'copy')).toMatchObject({ ai_policy: 'allow', agent_policy: 'ask' });
});

test('one scrolling list for a large import, with one choice per new project', async ({ page, world, ui }) => {
  const old = world.repo('old');
  const fresh = Array.from({ length: 24 }, (_, index) => world.repo(`shop-${index + 1}`));
  world.sublimeMerge([old, ...fresh].map((repo) => repo.path));
  await open(page, world, [old]);
  await page.getByRole('button', { name: 'Add projects' }).first().click();
  await button(page, 'Take over from Sublime Merge').click();
  await button(page, 'Add 24 projects').click();
  const choices = dialog(page).getByRole('combobox');
  await expect(choices).toHaveCount(24);
  await expect(choices.first()).toBeFocused();
  await expect(dialog(page).getByRole('combobox', { name: 'old' })).toHaveCount(0);
  expect(await choices.evaluateAll((all) => all.every((one) => (one as HTMLSelectElement).value === 'ask'))).toBe(true);
  await page.setViewportSize({ width: 860, height: 600 });
  const list = page.locator('.added-policies');
  expect(await list.evaluate((area) => area.scrollHeight > area.clientHeight)).toBe(true);
  await page.keyboard.press('ArrowDown');
  await expect(choices.first()).toHaveValue('allow');
  await page.keyboard.press('Tab');
  await expect(choices.nth(1)).toBeFocused();
  await page.keyboard.press('End');
  await expect(choices.nth(1)).toHaveValue('local_only');
  await check(page, `${ui}-consent-added-many`);

  // Another window has already decided for this project.
  await choices.last().selectOption('allow');
  const last = await find(page, (await choices.last().getAttribute('aria-label'))!);
  await call(page, 'PUT', `/projects/${last.id}`, { ...last, ai_policy: 'local_only' });
  await expect(button(page, 'Save')).toBeInViewport({ ratio: 1 });
  await button(page, 'Save').click();
  await expect(dialog(page)).toHaveCount(0);
  const saved = await projects(page);
  expect(saved.filter((one) => one.ai_policy === 'allow')).toHaveLength(1);
  expect(saved.filter((one) => one.ai_policy === 'local_only')).toHaveLength(2);
  expect((await find(page, last.name)).ai_policy).toBe('local_only');
  expect((await find(page, 'old')).ai_policy).toBe('ask');
});

test('a first commit can be put off before deciding about cloud models', async ({ page, world }) => {
  const folder = join(world.projects, 'plain');
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, 'notes.txt'), 'a note');
  await open(page, world, [world.repo('shop')]);
  await drop(page, folder);
  await button(page, 'Set up Git').click();
  await expect(button(page, 'Commit 1 file')).toBeVisible();
  await expect(dialog(page)).toHaveCount(1);
  await button(page, 'Later').click();
  await expect(button(page, 'Local models only')).toBeVisible();
  await expect(dialog(page)).toContainText('plain');
  await button(page, 'Local models only').click();
  await expect(dialog(page)).toHaveCount(0);
  expect((await find(page, 'plain')).ai_policy).toBe('local_only');
});

test('opening a submodule asks about the submodule, independent of its parent', async ({ page, world }) => {
  const { repo } = used(world);
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Submodules, show all' }).click();
  await button(page, `Open ${PLACE}`).click();
  await expect(button(page, 'Later')).toBeFocused();
  await expect(dialog(page)).toContainText('图 标');
  await button(page, 'Allow for this project').click();
  await expect(dialog(page)).toHaveCount(0);
  expect((await find(page, '图 标')).ai_policy).toBe('allow');
  expect((await find(page, 'shop')).ai_policy).toBe('ask');
});

test('a project and a worktree added together share a single question', async ({ page, world }) => {
  const shop = world.repo('shop');
  shop.write('notes.txt', 'a note');
  shop.commit('start');
  const tree = join(world.projects, 'shop-fix');
  shop.git('worktree', 'add', '-q', '-b', 'fix', tree);
  await open(page, world, []);
  await page.getByRole('main').getByRole('button', { name: 'Add projects' }).click();
  await addFolder(page, world.projects, 2);
  await expect(button(page, 'Later')).toBeFocused();
  await expect(dialog(page)).toContainText('shop');
  await page.keyboard.press('Escape');
  await expect(dialog(page)).toHaveCount(0);
  expect((await projects(page)).map(({ ai_policy }) => ai_policy)).toEqual(['ask']);
});

test('waits for the guide, then skips a project already decided elsewhere', async ({ page, world }) => {
  const shop = world.repo('shop');
  const blog = world.repo('blog');
  await open(page, world, []);
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), guide_done: false });
  await page.reload();
  await button(page, 'Skip').click();
  await addFolder(page, shop.path);
  await expect(dialog(page)).toContainText('1 project is in the list already');
  const added = await find(page, 'shop');
  await call(page, 'PUT', `/projects/${added.id}`, { ...added, ai_policy: 'local_only' });
  await addFolder(page, blog.path);
  await expect(dialog(page)).toContainText('2 projects are in the list already');
  await button(page, 'Skip').click();
  await expect(button(page, 'Later')).toBeFocused();
  await expect(dialog(page)).toContainText('blog');
  await page.keyboard.press('Escape');
  await expect(dialog(page)).toHaveCount(0);
  expect((await find(page, 'shop')).ai_policy).toBe('local_only');
});

test('a failed save leaves only the remaining choices to be saved again', async ({ page, world }) => {
  world.repo('shop');
  world.repo('blog');
  await open(page, world, []);
  await page.getByRole('main').getByRole('button', { name: 'Add projects' }).click();
  await addFolder(page, world.projects, 2);
  const choices = dialog(page).getByRole('combobox');
  await expect(choices).toHaveCount(2);
  await choices.first().selectOption('allow');
  await choices.last().selectOption('local_only');
  let writes = 0;
  await page.route('**/api/v1/projects/*', async (route) => {
    if (route.request().method() === 'PUT' && ++writes === 2) {
      await route.fulfill({ status: 500, json: { code: 'io_failed' } });
    } else await route.continue();
  });
  await button(page, 'Save').click();
  await expect(choices).toHaveCount(1);
  await expect(choices.first()).toHaveValue('local_only');
  await button(page, 'Save').click();
  await expect(dialog(page)).toHaveCount(0);
  expect(writes).toBe(3);
  expect((await projects(page)).map(({ ai_policy }) => ai_policy).sort()).toEqual(['allow', 'local_only']);
});
