import type { Page } from '@playwright/test';
import type { Project } from '../src/api/types';
import { check } from './checks';
import { call, expect, open, speak, test } from './world';

const settings = (page: Page) => page.getByRole('dialog', { name: 'Settings', exact: true });
const permissions = (page: Page) => settings(page).getByRole('tabpanel', { name: 'Permissions' });
const cloud = (page: Page, name: string) => permissions(page).getByRole('combobox', { name: `Cloud models can read code · ${name}`, exact: true });
const tasks = (page: Page, name: string) => permissions(page).getByRole('combobox', { name: `Agents can run tasks · ${name}`, exact: true });
const saved = async (page: Page, name: string): Promise<Project> =>
  (await call(page, 'GET', '/projects')).projects.find((one: Project) => one.name === name);

test('the tab after Board can be used from the keyboard, including after a row moves', async ({ page, world }) => {
  await open(page, world, [world.repo('apple'), world.repo('garden'), world.repo('shop')]);
  await page.keyboard.press('Control+,');
  const board = settings(page).getByRole('tab', { name: 'Board' });
  await board.click();
  await board.press('ArrowRight');
  const tab = settings(page).getByRole('tab', { name: 'Permissions', selected: true });
  await expect(tab).toBeFocused();
  const share = permissions(page).getByRole('combobox', { name: 'Default for all projects' });
  await expect(share).toBeEnabled();
  await page.keyboard.press('Tab');
  await expect(share).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(permissions(page).getByRole('button', { name: 'View questions between agents…' })).toBeFocused();
  await page.keyboard.press('Tab');
  const search = permissions(page).getByRole('searchbox');
  await expect(search).toBeFocused();
  const rows = permissions(page).getByRole('listitem');
  await expect(rows).toHaveCount(3);
  await expect(permissions(page).getByRole('heading', { name: 'Project permissions' })).toBeVisible();
  await expect(cloud(page, 'apple').locator('option')).toHaveText(['Ask the first time', 'Always allow', 'Local models only']);
  await expect(tasks(page, 'apple').locator('option')).toHaveText(['Ask the first time', 'Always allow']);
  await expect(rows.locator('.logo')).toHaveCount(3);
  await page.keyboard.press('Tab');
  const code = cloud(page, 'apple');
  await expect(code).toBeFocused();
  await code.selectOption('allow');
  await expect(page.getByRole('status').filter({ hasText: 'Saved' }).filter({ hasText: 'apple' })).toBeVisible();
  await expect(rows.last()).toContainText('apple');
  await expect(code).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(tasks(page, 'apple')).toBeFocused();
  await tasks(page, 'apple').selectOption('allow');
  await expect.poll(() => saved(page, 'apple')).toMatchObject({ ai_policy: 'allow', agent_policy: 'allow' });
  await search.fill('MISSING');
  await expect(permissions(page)).toContainText('No project matches');
  await search.fill('ApP');
  await expect(rows).toHaveCount(1);
  await expect(rows).toContainText('apple');

  await page.keyboard.press('Tab');
  await page.keyboard.press('Escape');
  await expect(settings(page)).not.toBeVisible();
  const row = page.getByRole('navigation').getByRole('listitem').filter({ hasText: 'apple' });
  await row.hover();
  await row.getByRole('button', { name: 'Settings for apple' }).click();
  await expect(page.getByLabel('Agents and the files of this project')).toHaveValue('allow');
  await page.getByLabel('AI and the code of this project').selectOption('local_only');
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await page.keyboard.press('Control+k');
  await page.keyboard.type('permissions');
  await expect(page.getByRole('option', { name: /Manage project permissions/, selected: true })).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(search).toBeFocused();
  await expect(code).toHaveValue('local_only');
  await expect(tasks(page, 'apple')).toBeDisabled();
  await code.selectOption('ask');
  await expect(tasks(page, 'apple')).toBeEnabled();
  await expect(tasks(page, 'apple')).toHaveValue('allow');
  await expect.poll(() => saved(page, 'apple')).toMatchObject({ ai_policy: 'ask', agent_policy: 'allow' });
});

test('AI services leads to permissions and saving leaves changes made elsewhere alone', async ({ page, world }) => {
  await open(page, world, [world.repo('shop')]);
  await page.keyboard.press('Control+,');
  await settings(page).getByRole('tab', { name: 'AI services' }).click();
  await settings(page).getByRole('button', { name: 'Manage project permissions' }).click();
  await expect(permissions(page).getByRole('searchbox')).toBeFocused();
  await expect(cloud(page, 'shop')).toHaveValue('ask');
  const before = await saved(page, 'shop');
  await call(page, 'PUT', `/projects/${before.id}`, { ...before, name: 'store', agent_policy: 'allow' });
  await cloud(page, 'shop').selectOption('local_only');
  await expect.poll(() => saved(page, 'store')).toMatchObject({ ai_policy: 'local_only', agent_policy: 'allow' });
  await expect(tasks(page, 'store')).toBeDisabled();
});

test('projects with the same name are distinct and a failed save restores the old value', async ({ page, world }) => {
  const first = world.repo('one/shop');
  const second = world.repo('two/shop');
  await open(page, world, [first, second]);
  await page.keyboard.press('Control+k');
  await page.keyboard.press('ArrowUp');
  await page.keyboard.press('Enter');
  await expect(permissions(page)).toContainText(first.path);
  await expect(permissions(page)).toContainText(second.path);
  await page.route('**/api/v1/projects/*', async (route) => {
    if (route.request().method() === 'PUT') await route.fulfill({ status: 500, json: { code: 'io_failed' } });
    else await route.continue();
  });
  const choice = cloud(page, second.path);
  await choice.focus();
  await choice.selectOption('allow');
  await expect(page.getByRole('alert').filter({ hasText: 'A file could not be read or written' })).toBeVisible();
  await expect(choice).toHaveValue('ask');
  await expect(choice).toBeFocused();
  await expect(cloud(page, first.path)).toHaveValue('ask');
  await expect(page.getByRole('status').filter({ hasText: 'Saved' })).toHaveCount(0);
});

test('the permissions list has a useful empty state', async ({ page, world }) => {
  await open(page, world, []);
  await page.keyboard.press('Control+,');
  await settings(page).getByRole('tab', { name: 'Permissions' }).click();
  await expect(permissions(page)).toContainText('No projects yet');
  await expect(permissions(page).getByRole('combobox')).toHaveCount(1);
});

for (const [language, tab] of [['de', 'Berechtigungen'], ['zh-CN', '许可'], ['en', 'Permissions']] as const) {
  test(`long project names and all three choices fit in ${language}`, async ({ page, world, ui }) => {
    const repos = [world.repo('alpha'), world.repo('a-long-project-name-with-no-short-form'.repeat(3)), world.repo('商店')];
    await open(page, world, repos);
    await speak(page, language);
    await page.keyboard.press('Control+,');
    await page.getByRole('dialog').getByRole('tab', { name: tab, exact: true }).click();
    await expect(page.getByRole('tabpanel', { name: tab }).getByRole('combobox')).toHaveCount(10);
    for (const [width, colorScheme] of [[860, 'light'], [1360, 'dark']] as const) {
      await page.setViewportSize({ width, height: 860 });
      await page.emulateMedia({ colorScheme });
      await check(page, `${ui}-permissions-${language}-${width}`);
    }
  });
}
