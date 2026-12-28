import { existsSync, readFileSync, renameSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { download, PLACE, used } from './samples-submodules';
import { agree, call, expect, open, openView, Repo, speak, test, type World } from './world';

const dialog = (page: Page) => page.getByRole('dialog').last();
const title = (page: Page) => page.getByRole('heading', { level: 1 });
const sidebar = (page: Page) => page.getByRole('list', { name: 'Worktrees of shop' });

/** A project with a branch that is not open anywhere. */
function shop(world: World) {
  const repo = world.repo('shop');
  repo.write('.gitignore', '*.log\n');
  repo.write('menu.txt', 'soup\n');
  repo.commit('feat: start');
  repo.git('branch', 'fix/prices');
  return repo;
}

/** Another folder of the repository, next to it. */
function beside(repo: Repo, name: string, branch: string, fresh = false) {
  const path = join(repo.path, '..', name);
  repo.git('worktree', 'add', '-q', ...(fresh ? ['-b', branch, path] : [path, branch]));
  return new Repo(path);
}

async function openTrees(page: Page) {
  await page.getByRole('button', { name: /^shop/ }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Worktrees' }).click();
  await expect(dialog(page)).toContainText('Several branches can be open at once');
}

test('a branch gets a folder of its own, and the project stays one', async ({ page, world, ui }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  await openView(page, 'Branches and backups');
  await page.getByText('fix/prices', { exact: true }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Open in a new worktree' }).click();
  await expect(dialog(page)).toContainText('Ignored files stay behind');
  const folder = dialog(page).getByLabel('Folder');
  await expect(folder).toHaveValue(/shop.*prices/);
  await check(page, `trees-new-${ui}`);
  const path = await folder.inputValue();
  await dialog(page).getByRole('button', { name: 'Create' }).click();

  // It is shown at once, below the project it belongs to.
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(title(page)).not.toHaveText('shop');
  await expect(sidebar(page).getByRole('button', { name: 'fix/prices' })).toHaveAttribute('aria-current', 'true');
  const made = new Repo(path);
  expect(made.git('branch', '--show-current')).toBe('fix/prices');
  expect(repo.git('branch', '--show-current')).toBe('main');

  // Its changes are its own. The history belongs to both.
  made.write('menu.txt', 'soup 4.50\n');
  await openView(page, 'Changes');
  await expect(page.getByText('menu.txt').first()).toBeVisible();
  await check(page, `trees-open-${ui}`);
  await page.reload();
  await expect(sidebar(page).getByRole('button', { name: 'fix/prices' })).toHaveAttribute('aria-current', 'true');

  // From the other side, the branch leads there instead of being switched to.
  await openView(page, 'Branches and backups');
  if (ui === 'glass') await page.getByRole('button', { name: /^main/ }).last().click();
  await expect(page.getByRole('button', { name: 'Go to that folder' })).toHaveCount(1);
  await check(page, `trees-branches-${ui}`);
  await page.getByRole('button', { name: 'Go to that folder' }).click();
  await expect(title(page)).toHaveText('shop');
  await expect(sidebar(page).getByRole('button', { name: 'fix/prices' })).not.toHaveAttribute('aria-current');
});

test('lists all folders, and says what goes away with one', async ({ page, world, ui }) => {
  const repo = shop(world);
  const work = beside(repo, 'shop 副本', 'fix/prices');
  work.write('menu.txt', 'soup 4.50\n');
  work.write('new.txt', 'new\n');
  work.write('run.log', 'log\n');
  const gone = beside(repo, 'gone', 'old', true);
  rmSync(gone.path, { recursive: true });
  await open(page, world, [repo]);
  await openTrees(page);
  await expect(dialog(page)).toContainText('2 files with uncommitted changes');
  await expect(dialog(page)).toContainText('of ignored files');
  await expect(dialog(page)).toContainText('One folder is gone');
  await check(page, `trees-list-${ui}`);

  await dialog(page).getByRole('button', { name: 'Clean up' }).click();
  await check(page, `trees-forget-${ui}`);
  await agree(page, 'Clean up');
  await expect(dialog(page)).not.toContainText('One folder is gone');
  expect(repo.git('branch', '--list', 'old').trim()).toBe('old');

  // Locked, it cannot be deleted.
  await dialog(page).getByRole('button', { name: 'Lock shop 副本', exact: true }).click();
  await dialog(page).getByLabel('Reason').fill('on a stick');
  await agree(page, 'Lock');
  await expect(dialog(page)).toContainText('Reason for the lock: on a stick');
  await expect(dialog(page).getByRole('button', { name: 'Delete shop 副本' })).toHaveCount(0);
  await dialog(page).getByRole('button', { name: 'Unlock shop 副本' }).click();

  // The first answer is "no", and nothing has happened yet.
  await dialog(page).getByRole('button', { name: 'Delete shop 副本' }).click();
  await expect(dialog(page)).toContainText('Uncommitted changes (saved in a backup first)');
  await expect(dialog(page)).toContainText('run.log');
  await expect(dialog(page).getByRole('button', { name: 'Cancel' })).toBeFocused();
  await check(page, `trees-remove-${ui}`);
  await agree(page, 'Cancel');
  expect(existsSync(work.path)).toBe(true);

  // Something is added while the question is open: it asks again.
  await dialog(page).getByRole('button', { name: 'Delete shop 副本' }).click();
  await expect(dialog(page)).toContainText('new.txt');
  work.write('late.txt', 'late\n');
  await agree(page, 'Delete');
  await expect(dialog(page)).toContainText('late.txt');
  await agree(page, 'Delete');
  await expect(page.getByText('shop 副本 deleted')).toBeVisible();
  expect(existsSync(work.path)).toBe(false);
  expect(repo.git('branch', '--list', 'fix/prices').trim()).toBe('fix/prices');
  await expect(sidebar(page)).toHaveCount(0);
});

test('a setting that is changed in a folder takes nothing back', async ({ page, world }) => {
  const repo = shop(world);
  for (const folder of ['docs', 'wiki']) repo.write(`${folder}/Home.md`, `# ${folder}\n`);
  repo.commit('docs: two of them');
  beside(repo, 'work', 'other', true);
  await open(page, world, [repo]);
  const project = async () => (await call(page, 'GET', '/projects')).projects[0];
  const { id } = await project();
  const allow = async (policy: string) => call(page, 'PUT', `/projects/${id}`, { ...(await project()), ai_policy: policy });
  await allow('allow');
  await page.reload();
  await sidebar(page).getByRole('button', { name: 'other' }).click();
  await openView(page, 'Wiki');
  const folder = page.getByRole('combobox', { name: 'Folder', exact: true });
  await expect(folder).toBeVisible();
  // Another window has taken the permission back. This one does not know it.
  await allow('ask');
  const now = await folder.inputValue();
  await folder.selectOption(now === 'docs' ? 'wiki' : 'docs');
  await expect.poll(async () => (await project()).wiki).toBe(now === 'docs' ? 'wiki' : 'docs');
  expect((await project()).ai_policy).toBe('ask');
});

test('an entry that still holds work of a submodule asks about it', async ({ page, world, ui }) => {
  const { repo } = used(world);
  const work = beside(repo, 'work', 'try', true);
  download(world, work.path);
  const inside = new Repo(join(work.path, PLACE));
  inside.git('commit', '-q', '--allow-empty', '-m', 'mine');
  renameSync(work.path, `${work.path}-moved`);
  const loose = beside(repo, 'loose', 'other', true);
  rmSync(join(loose.path, '.git'));
  await open(page, world, [repo]);
  await openTrees(page);
  await expect(dialog(page)).toContainText('2 folders are gone');
  await expect(dialog(page)).toContainText('it lost its link to the repository');
  await check(page, `trees-gone-${ui}`);
  await dialog(page).getByRole('button', { name: 'Clean up' }).click();
  const lost = dialog(page).getByRole('list', { name: /^Work in submodules/ });
  await expect(lost.getByRole('listitem')).toHaveText([`${join(work.path, PLACE)}: 1 commit not pushed`]);
  await expect(dialog(page)).not.toContainText('Branches and commits stay');
  await expect(dialog(page).getByRole('button', { name: 'Cancel' })).toBeFocused();
  await check(page, `trees-forget-lost-${ui}`);
  await agree(page, 'Cancel');
  expect(repo.git('worktree', 'list').trim().split('\n')).toHaveLength(3);
  await dialog(page).getByRole('button', { name: 'Clean up' }).click();
  await expect(lost).toBeVisible();
  await agree(page, 'Clean up');
  await expect(page.getByText('Cleaned up')).toBeVisible();
  expect(repo.git('worktree', 'list').trim().split('\n')).toHaveLength(1);
  // Its files are none of the business of Git.
  expect(existsSync(join(loose.path, 'menu.txt'))).toBe(true);
});

test('deletes the folder that is open, and goes back to the project', async ({ page, world }) => {
  const repo = shop(world);
  const work = beside(repo, 'work', 'fix/prices');
  await open(page, world, [repo]);
  await sidebar(page).getByRole('button', { name: 'fix/prices' }).click();
  await expect(title(page)).toHaveText('work');
  // The board, the tasks and the settings are those of the project.
  await page.getByRole('button', { name: 'Worktree of shop, show all' }).click();
  await expect(dialog(page)).toContainText('Open now');
  await page.keyboard.press('Escape');
  await sidebar(page).getByRole('button', { name: 'fix/prices' }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Delete' }).click();
  await agree(page, 'Delete');
  await expect(title(page)).toHaveText('shop');
  await expect(page.getByText('work deleted')).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(0);
  expect(existsSync(work.path)).toBe(false);
});

test('a commit can be looked at in a folder without a branch', async ({ page, world, ui }) => {
  const repo = shop(world);
  repo.write('menu.txt', 'stew\n');
  repo.commit('feat: stew');
  await open(page, world, [repo]);
  await openView(page, 'History');
  await page.getByText('feat: start').first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Look at it in a new worktree' }).click();
  await expect(dialog(page).getByLabel('Commit ID')).toHaveValue(repo.git('rev-parse', 'HEAD~1'));
  const folder = dialog(page).getByLabel('Folder');
  // The usual place comes a moment later. Typing just then would add to it.
  await expect(folder).toHaveValue(/shop-[0-9a-f]+$/);
  // Not inside of the project, where it would be committed.
  await folder.fill(join(repo.path, 'inside'));
  await dialog(page).getByRole('button', { name: 'Create' }).click();
  await expect(page.getByText('This place is inside a repository').first()).toBeVisible();
  await check(page, `trees-inside-${ui}`);
  const path = join(repo.path, '../look');
  await folder.fill(path);
  await dialog(page).getByRole('button', { name: 'Create' }).click();
  await expect(title(page)).toHaveText('look');
  expect(readFileSync(join(path, 'menu.txt'), 'utf8')).toBe('soup\n');
  await page.keyboard.press('Control+k');
  await dialog(page).getByRole('combobox').fill('shop look');
  await expect(dialog(page).getByRole('option')).toContainText('no branch (detached HEAD)');
  await expect(dialog(page).getByRole('option')).toContainText(repo.git('rev-parse', 'HEAD~1').slice(0, 8));
});

for (const look of [
  { name: 'phone', width: 320, height: 640, scheme: 'dark' as const, language: 'de' as const, menu: 'Worktrees' },
  { name: 'half', width: 860, height: 700, scheme: 'dark' as const, language: 'zh-CN' as const, menu: /^工作目录/ },
]) {
  test(`fits on a ${look.name} screen`, async ({ page, world, ui }) => {
    const repo = shop(world);
    const work = beside(repo, 'shop-with-a-rather-long-name-of-its-own', 'feat/a-very-long-name-for-a-branch-that-goes-on-and-on', true);
    work.write('menu.txt', 'soup 4.50\n');
    for (let at = 1; at <= 6; at += 1) beside(repo, `more-${at}`, `more/${at}`, true);
    rmSync(beside(repo, 'gone', 'old', true).path, { recursive: true });
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize(look);
    await open(page, world, [repo]);
    await speak(page, look.language);
    const name = (step: string) => `trees-${look.name}-${step}-${ui}`;
    const row = page.getByRole('button', { name: /^shop/ }).first();
    if (await row.isHidden()) await page.getByRole('button', { name: /^(显示项目列表|Projekte anzeigen)$/ }).click();
    await expect(page.locator('.trees-row')).toHaveCount(6);
    await check(page, name('side'));
    await row.click({ button: 'right' });
    await page.getByRole('menuitem', { name: look.menu }).click();
    await expect(dialog(page)).toContainText('gone');
    await check(page, name('list'));
    await dialog(page).locator('.trees-head button').click();
    await dialog(page).getByRole('combobox').selectOption('old');
    // Its folder is gone, so nobody can go there.
    await expect(dialog(page).getByRole('button', { name: /^(管理工作目录|Worktrees verwalten)$/ })).toBeVisible();
    await check(page, name('new'));
  });
}

test('Ctrl+K finds other worktrees by parent and branch', async ({ page, world, ui }) => {
  const repo = shop(world);
  beside(repo, 'prices', 'fix/prices');
  await open(page, world, [world.repo('other'), repo]);
  await page.keyboard.press('Control+k');
  const search = dialog(page).getByRole('combobox');
  await search.fill('shop');
  const options = dialog(page).getByRole('option');
  await expect(options.locator('.labels').filter({ hasText: 'main' })).toHaveCount(1);
  await expect(options.filter({ hasText: 'Worktree of shop' })).toContainText('fix/prices');
  await check(page, `trees-switcher-${ui}`);
  await search.fill('shop fix/prices');
  await expect(options).toHaveCount(1);
  await search.press('Enter');
  await expect(title(page)).toHaveText('prices');
  await expect(sidebar(page).getByRole('button', { name: 'fix/prices' })).toHaveAttribute('aria-current', 'true');
});
