import { existsSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { parted, PLACE, shop, unpushed, used } from './samples-submodules';
import { agree, call, expect, open, openView, speak, sync, test, type Repo } from './world';

// A submodule as a project of its own, and conflicts about which commit it belongs at.

const dialog = (page: Page) => page.getByRole('dialog').last();
const list = (page: Page) => page.getByRole('navigation').first();
const title = (page: Page) => page.getByRole('heading', { level: 1 });
const short = (commit: string) => commit.slice(0, 8);
/** In the list of conflicts. The sidebar can have a row with the same name. */
const fileOf = (page: Page) => page.getByRole('tabpanel').getByRole('button', { name: /^libs\/图 标/ }).first();
/** The commit in the index. During a conflict there is one for each side instead, and `rev-parse` would end the test. */
const noted = (repo: Repo) => / (\w+) 0\t/.exec(repo.git('ls-files', '--stage', '--', PLACE))?.[1];

test('a submodule can be opened like a project, below the one it belongs to', async ({ page, world, ui }) => {
  const { repo } = used(world);
  const other = world.repo('zoo');
  other.write('a.txt', 'a\n');
  other.commit('feat: start');
  await open(page, world, [repo, other]);
  const { projects } = await call(page, 'GET', '/projects');
  const shop = projects.find((one: { name: string }) => one.name === 'shop');
  await call(page, 'PUT', `/projects/${shop.id}`, { ...shop, group: 'Work', ai_policy: 'allow' });
  await page.reload();
  await list(page).getByRole('button', { name: /^shop/ }).first().click();
  await page.getByRole('button', { name: 'Submodules, show all' }).click();
  await dialog(page).getByRole('button', { name: `Open ${PLACE}` }).click();
  await expect(page.getByText('图 标 is on the list now, below shop')).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(title(page)).toContainText('图 标');
  const row = list(page).getByRole('listitem').filter({ hasText: 'part of shop' });
  await expect(row).toHaveCount(1);
  await check(page, `parts-list-${ui}`);

  // Right below its project, a little further in.
  const [above, below] = await Promise.all([
    list(page).getByRole('button', { name: /^shop/ }).first().boundingBox(),
    row.getByRole('button').first().boundingBox(),
  ]);
  expect(below!.x).toBeGreaterThan(above!.x);
  expect(below!.y).toBeGreaterThan(above!.y);
  expect(below!.y - above!.y - above!.height).toBeLessThan(16);
  const now = await call(page, 'GET', '/projects');
  const icons = now.projects.find((one: { name: string }) => one.name === '图 标');
  expect(icons).toMatchObject({ group: 'Work', ai_policy: 'ask' });
  expect(now.parts).toEqual([{ project: icons.id, parent: shop.id }]);

  // Its place comes from its project.
  await row.getByRole('button').first().click({ button: 'right' });
  await expect(page.getByRole('menuitem', { name: 'Terminal' })).toBeVisible();
  await expect(page.getByRole('menuitem', { name: 'Pin to the top' })).toHaveCount(0);
  await expect(page.getByRole('menuitem', { name: 'Move to a group' })).toHaveCount(0);
  await page.getByRole('menuitem', { name: 'Project settings' }).click();
  await expect(dialog(page)).toContainText('This is a submodule of shop and always stays below it');
  await expect(dialog(page).getByLabel('Name')).toHaveValue('图 标');
  await expect(dialog(page).getByLabel('Group')).toHaveCount(0);
  await check(page, `parts-settings-${ui}`);
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);

  // A search for its name shows it without its project.
  await list(page).getByRole('searchbox', { name: 'Find a project' }).fill('标');
  await expect(list(page).getByRole('button', { name: /^shop/ })).toHaveCount(0);
  await expect(row).toBeVisible();
  await list(page).getByRole('searchbox', { name: 'Find a project' }).fill('');

  // It is not deleted from its project as long as it is on the list.
  await list(page).getByRole('button', { name: /^shop/ }).first().click();
  await page.getByRole('button', { name: 'Submodules, show all' }).click();
  await dialog(page).getByRole('button', { name: `Delete ${PLACE}` }).click();
  await expect(page.getByText('This folder is also in the project list by itself.')).toBeVisible();
  expect(existsSync(join(repo.path, PLACE, 'icon.txt'))).toBe(true);
  await dialog(page).getByRole('button', { name: 'Close' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await row.getByRole('button').first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Remove from list' }).click();
  await agree(page, 'Remove from list');
  await expect(row).toHaveCount(0);
  expect(existsSync(join(repo.path, PLACE, 'icon.txt'))).toBe(true);
});

test('changes inside a submodule lead to the submodule', async ({ page, world }) => {
  const { repo, inside } = used(world);
  inside.write('icon.txt', 'mine\n');
  await open(page, world, [repo]);
  await openView(page, 'Changes');
  await page.getByRole('list', { name: 'Not staged' }).getByText('图 标').click();
  await expect(page.locator('.submodule-step')).toContainText('Files inside have changed');
  await page.getByRole('button', { name: `Open ${PLACE}` }).click();
  await expect(title(page)).toContainText('图 标');
  await expect(page.getByRole('list', { name: 'Not staged' })).toContainText('icon.txt');
});

test('the question about a push leads to the submodule', async ({ page, world, ui }) => {
  const { repo } = unpushed(world);
  await open(page, world, [repo]);
  await sync(page, ui, 'Push');
  await dialog(page).getByRole('button', { name: 'Go to the submodule' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(title(page)).toContainText('图 标');
  // Nothing was pushed on the way.
  expect(repo.git('ls-remote', 'origin', 'main')).not.toContain(repo.git('rev-parse', 'HEAD'));
});

test('a conflict about a submodule is a choice between commits', async ({ page, world, ui }) => {
  const { repo, inside, ours, theirs } = parted(world);
  await open(page, world, [repo]);
  await openView(page, 'Conflicts');
  await fileOf(page).click();
  const sides = page.locator('.submodule-sides');
  await expect(sides).toContainText(`Commit ${short(ours)}`);
  await expect(sides).toContainText(`Commit ${short(theirs)}`);
  await expect(sides).toContainText('feat: left');
  await expect(sides).toContainText('feat: right');
  await expect(page.getByText('Each side has commits that the other one lacks')).toBeVisible();
  await check(page, `parts-conflict-${ui}`);

  await page.getByRole('button', { name: 'Use B', exact: true }).click();
  await expect(dialog(page)).toContainText(`The project records commit ${short(theirs)}`);
  await expect(dialog(page).getByRole('button', { name: 'Cancel' })).toBeFocused();
  await agree(page, 'Use this commit');
  await expect.poll(() => noted(repo)).toBe(theirs);
  expect(inside.git('rev-parse', 'HEAD')).toBe(ours);
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect.poll(() => repo.git('ls-files', '--unmerged')).toContain(theirs);

  // Whoever wants both merges them in the submodule, and comes back.
  await fileOf(page).click();
  await page.getByRole('button', { name: `Open ${PLACE}` }).click();
  await expect(title(page)).toContainText('图 标');
  inside.git('merge', '-q', '--no-edit', 'right');
  const both = inside.git('rev-parse', 'HEAD');
  await list(page).getByRole('button', { name: /^shop/ }).first().click();
  await openView(page, 'Conflicts');
  await fileOf(page).click();
  await expect(page.getByText('It contains all commits of both sides.')).toBeVisible();
  await expect(page.getByText('Want both?')).toHaveCount(0);
  await check(page, `parts-conflict-both-${ui}`);
  await page.getByRole('button', { name: 'Use what is open' }).click();
  await agree(page, 'Use this commit');
  await expect.poll(() => noted(repo)).toBe(both);
});

for (const look of [
  { name: 'phone', width: 320, height: 640, scheme: 'dark' as const, language: 'de' as const },
  { name: 'half', width: 860, height: 700, scheme: 'dark' as const, language: 'zh-CN' as const },
]) {
  test(`fits on a ${look.name} screen`, async ({ page, world, ui }) => {
    const { repo } = parted(world);
    const words = {
      de: { conflicts: 'Konflikte', open: `${PLACE} öffnen`, list: 'Projekte anzeigen', part: 'gehört zu shop' },
      'zh-CN': { conflicts: '冲突', open: `打开 ${PLACE}`, list: '显示项目列表', part: '属于 shop' },
    }[look.language];
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize(look);
    await open(page, world, [repo]);
    await speak(page, look.language);
    await openView(page, words.conflicts);
    await fileOf(page).click();
    await expect(page.locator('.submodule-commits li').first()).toBeVisible();
    await check(page, `parts-${look.name}-conflict-${ui}`);
    await page.getByRole('button', { name: words.open }).click();
    await expect(title(page)).toContainText('图 标');
    const row = page.getByText(words.part).first();
    if (await row.isHidden()) await page.getByRole('button', { name: words.list }).click();
    await expect(row).toBeVisible();
    await check(page, `parts-${look.name}-list-${ui}`);
  });
}

test('Ctrl+K opens downloaded modules and lists each only once', async ({ page, world, ui }) => {
  const { repo, inside } = used(world);
  inside.git('switch', '-q', '-c', 'icons/design');
  await open(page, world, [repo, world.repo('other')]);
  await list(page).getByRole('button', { name: /^other/ }).first().click();
  await page.keyboard.press('Control+k');
  const search = dialog(page).getByRole('combobox');
  const hits = dialog(page).getByRole('option');
  await search.fill('shop 图 标');
  await expect(hits).toHaveCount(1);
  await expect(hits).toContainText('Submodule of shop');
  await expect(hits).toContainText('icons/design');
  await check(page, `parts-switcher-${ui}`);
  await search.press('Enter');
  await expect(title(page)).toHaveText('图 标');
  await page.keyboard.press('Control+k');
  await search.fill('icons/design');
  await expect(hits).toHaveCount(1);
  await expect(hits.locator('.labels')).toHaveText('icons/design');
});

test('a missing module in the file tree leads to its details without downloading', async ({ page, world }) => {
  const { repo, inside } = shop(world);
  await open(page, world, [repo]);
  await page.getByRole('treeitem', { name: /Submodule of shop.*Not downloaded/ }).click();
  await expect(dialog(page)).toContainText(PLACE);
  await expect(dialog(page)).toContainText('Not downloaded');
  expect(existsSync(join(inside.path, 'icon.txt'))).toBe(false);
});
