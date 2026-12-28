import { existsSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { hosted } from './hub';
import { PLACE, shop } from './samples-submodules';
import { agree, call, expect, open, speak, test, type Repo, type World } from './world';

const dialog = (page: Page) => page.getByRole('dialog').last();
const staged = (repo: Repo) => repo.git('-c', 'core.quotePath=false', 'status', '--porcelain');

/** Downloaded, at the oldest of its three versions. */
async function start(page: Page, world: World) {
  const made = shop(world);
  await open(page, world, [made.repo]);
  await page.locator('.submodule-bar').getByRole('button', { name: 'Download…' }).click();
  await agree(page, 'Update 1');
  await expect(page.getByText('1 submodule updated')).toBeVisible();
  await page.getByRole('button', { name: 'Submodules, show all' }).click();
  await expect(dialog(page)).toContainText('As recorded');
  return made;
}

test('adds a submodule after showing where the address leads', async ({ page, world, ui }) => {
  shop(world);
  const repo = world.repo('plain');
  repo.git('remote', 'add', 'origin', 'git@github.com:ann/plain.git');
  repo.write('a.txt', 'a\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: /^plain/ }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Add a submodule' }).click();
  const add = dialog(page).getByRole('button', { name: 'Download and add' });
  const address = dialog(page).getByRole('textbox', { name: /^Address/ });
  await expect(address).toBeFocused();
  await expect(add).toBeDisabled();
  await address.fill('ext::touch bad');
  await expect(dialog(page).getByRole('status')).toContainText('Its address would start a program');
  await address.fill('https://ann:never-show-this@example.com/icons.git');
  await expect(dialog(page).getByRole('status')).toContainText('The address holds a password');
  await expect(add).toBeDisabled();
  await address.fill('https://example.com/icons.git');
  await expect(dialog(page)).toContainText('Other server: example.com');
  await address.fill('../icons.git');
  await expect(dialog(page)).toContainText('git@github.com:ann/icons.git');
  await expect(dialog(page).getByLabel('Folder in the project')).toHaveValue('icons');
  await dialog(page).getByLabel('Folder in the project').fill('a.txt');
  await check(page, `submodule-new-${ui}`);
  await add.click();
  await expect(page.getByText('Something else is already there.')).toBeVisible();
  await dialog(page).getByLabel('Folder in the project').fill(PLACE);
  await dialog(page).getByLabel('Folder in the project').press('Enter');
  await expect(page.getByText(`${PLACE} added`)).toBeVisible({ timeout: 15_000 });
  await expect(dialog(page)).toContainText('As recorded');
  expect(repo.read(`${PLACE}/icon.txt`)).toBe('version 3\n');
  expect(staged(repo)).toBe(`A  .gitmodules\nA  "${PLACE}"`);
  expect(repo.read('.gitmodules')).toContain('url = ../icons.git');

  // A staged module has a row of its own. Searching never opens it as an ordinary file.
  await page.keyboard.press('Escape');
  const search = page.getByRole('searchbox', { name: 'Find a file' });
  const part = page.getByRole('treeitem', { name: /Submodule of plain/ });
  await expect(part).toContainText(PLACE);
  await search.fill('libs');
  await expect(part).toContainText(repo.git('rev-parse', `:${PLACE}`).slice(0, 8));
  await search.fill('图 标');
  await expect(part).toBeVisible();
  await check(page, `submodule-file-tree-${ui}`);
  await search.press('Enter');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('图 标');
});

test('goes to the newest commit after showing what is new', async ({ page, world, ui }) => {
  const { repo, versions, inside } = await start(page, world);
  await dialog(page).getByRole('button', { name: `Look for new commits of ${PLACE}` }).click();
  await expect(dialog(page)).toContainText('Contacts: github.com');
  await check(page, `submodule-ask-${ui}`);
  await agree(page, 'Look');
  await expect(dialog(page)).toContainText('2 commits forward');
  await expect(dialog(page)).toContainText('feat: version 3');
  await expect(dialog(page)).toContainText('the branch main of the server');
  expect(inside.git('rev-parse', 'HEAD')).toBe(versions[0]);
  await check(page, `submodule-newest-${ui}`);
  await agree(page, 'Go to the newest one');
  await expect(page.getByText(`${PLACE} is at the newest commit`)).toBeVisible();
  await expect(dialog(page)).toContainText('As recorded');
  expect(inside.read('icon.txt')).toBe('version 3\n');
  expect(staged(repo)).toBe(`M  "${PLACE}"`);

  await dialog(page).getByRole('button', { name: `Look for new commits of ${PLACE}` }).click();
  await agree(page, 'Look');
  await expect(dialog(page)).toContainText('Already the newest one on main');
  await expect(dialog(page).getByRole('button', { name: 'Go to the newest one' })).toHaveCount(0);
});

test('shows the old and the new address next to each other', async ({ page, world, ui }) => {
  const { repo, inside } = await start(page, world);
  hosted(world, 'moved');
  await dialog(page).getByRole('button', { name: `Change the address of ${PLACE}` }).click();
  const change = dialog(page).getByRole('button', { name: 'Change', exact: true });
  await dialog(page).getByRole('textbox', { name: /^Address/ }).fill('../icons.git');
  await expect(dialog(page)).toContainText('This is the one it has now.');
  await expect(change).toBeDisabled();
  await dialog(page).getByRole('textbox', { name: /^Address/ }).fill('../moved.git');
  await expect(dialog(page)).toContainText('git@github.com:ann/moved.git');
  await check(page, `submodule-address-${ui}`);
  await change.click();
  await expect(page.getByText(`Address of ${PLACE} changed`)).toBeVisible();
  await expect(dialog(page)).toContainText('git@github.com:ann/moved.git');
  await expect(dialog(page)).toContainText('As recorded');
  expect(staged(repo)).toBe('M  .gitmodules');
  expect(inside.git('remote', 'get-url', 'origin')).toBe('git@github.com:ann/moved.git');
});

test('says what is lost before a submodule is removed', async ({ page, world, ui }) => {
  const { repo, inside } = await start(page, world);
  inside.write('icon.txt', 'mine\n');
  inside.write('.gitignore', '*.log\n');
  inside.write('build.log', 'x\n');
  const remove = dialog(page).getByRole('button', { name: `Delete ${PLACE}` });
  await remove.click();
  await expect(dialog(page)).toContainText(`Delete the submodule ${PLACE}?`);
  await expect(dialog(page)).toContainText('icon.txt');
  await expect(dialog(page)).toContainText('build.log');
  await expect(dialog(page).getByRole('button', { name: 'Cancel' })).toBeFocused();
  await check(page, `submodule-remove-${ui}`);
  await agree(page, 'Cancel');
  expect(inside.read('icon.txt')).toBe('mine\n');

  // Another repository in its folder is in no backup, so this does not go on.
  inside.write('tools/a.txt', 'a\n');
  repo.git('init', '-q', `${PLACE}/tools`);
  await remove.click();
  await expect(page.getByText('There are other repositories in its folder')).toBeVisible();
  // With wide letters the message lies on the button, so whoever goes on closes it first.
  await page.getByRole('alert').getByRole('button', { name: 'Dismiss message' }).click();
  inside.git('clean', '-q', '-ffd', 'tools');

  await remove.click();
  await agree(page, 'Delete submodule');
  await expect(page.getByText(`${PLACE} deleted`)).toBeVisible();
  await expect(dialog(page)).toContainText('This project has no submodules');
  await expect(dialog(page).getByRole('button', { name: 'Add a submodule' })).toBeVisible();
  await check(page, `submodule-none-${ui}`);
  expect(existsSync(join(repo.path, 'libs'))).toBe(false);
  expect(staged(repo)).toBe(`D  .gitmodules\nD  "${PLACE}"`);

  // Undone, it comes back without its server.
  repo.git('reset', '-q', '--hard');
  const { projects } = await call(page, 'GET', '/projects');
  const [one] = await call(page, 'GET', `/projects/${projects[0].id}/submodules`);
  expect(one).toMatchObject({ standing: { is: 'missing' }, contact: false });
});

for (const look of [
  { name: 'phone', width: 320, height: 640, scheme: 'dark' as const, language: 'de' as const, buttons: /ändern$|sehen$/ },
  { name: 'half', width: 860, height: 700, scheme: 'dark' as const, language: 'zh-CN' as const, buttons: /的地址$|新提交$/ },
]) {
  test(`fits on a ${look.name} screen`, async ({ page, world, ui }) => {
    await start(page, world);
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize(look);
    await speak(page, look.language);
    const name = (step: string) => `submodule-${look.name}-${step}-${ui}`;
    const list = async () => {
      await page.getByRole('button', { name: /^(子模块，查看全部|Submodule, alle ansehen)$/ }).click();
      await expect(dialog(page).getByRole('button', { name: look.buttons })).toHaveCount(2);
    };
    await list();
    await check(page, name('list'));
    await dialog(page).locator('.submodules-head button').first().click();
    const long = 'https://example.com/a-team-with-a-long-name/a-repository-with-a-long-name.git';
    await dialog(page).locator('input').first().fill(long);
    await expect(dialog(page).locator('.submodule-from')).toContainText('example.com');
    await check(page, name('new'));
    await page.keyboard.press('Escape');
    await dialog(page).getByRole('button', { name: look.buttons }).last().click();
    await dialog(page).locator('input').first().fill(long);
    await expect(dialog(page).getByRole('status')).toContainText('example.com');
    await check(page, name('address'));
    await page.keyboard.press('Escape');
    await dialog(page).getByRole('button', { name: look.buttons }).first().click();
    await dialog(page).locator('footer button').last().click();
    await expect(dialog(page)).toContainText('feat: version 3');
    await check(page, name('newest'));
  });
}
