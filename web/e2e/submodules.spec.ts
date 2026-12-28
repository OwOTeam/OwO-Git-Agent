import { existsSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { declare, moved, note, PLACE, shop } from './samples-submodules';
import { agree, expect, open, openView, speak, test } from './world';

const dialog = (page: Page) => page.getByRole('dialog').last();
const bar = (page: Page) => page.locator('.submodule-bar');

async function download(page: Page) {
  await bar(page).getByRole('button', { name: 'Download…' }).click();
  await agree(page, 'Update 1');
  await expect(page.getByText('1 submodule updated')).toBeVisible();
}

test('downloads after asking, and follows the project', async ({ page, world, ui }) => {
  const { repo, versions, inside } = shop(world);
  await open(page, world, [repo]);
  await expect(bar(page)).toContainText('1 submodule is not downloaded yet.');
  await check(page, `submodules-bar-${ui}`);
  expect(existsSync(join(inside.path, 'icon.txt'))).toBe(false);

  await bar(page).getByRole('button', { name: 'Download…' }).click();
  await expect(dialog(page)).toContainText('Contacts: github.com');
  await expect(dialog(page)).toContainText('git@github.com:ann/icons.git');
  await expect(dialog(page)).toContainText(`Is downloaded, at commit ${versions[0]!.slice(0, 8)}`);
  await check(page, `submodules-download-${ui}`);
  await agree(page, 'Update 1');
  await expect(page.getByText('1 submodule updated')).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(inside.read('icon.txt')).toBe('version 1\n');
  await expect(bar(page)).toHaveCount(0);

  // The project moves on. Until something changes again, it can be put off.
  moved(repo, versions[1]!);
  await expect(bar(page)).toContainText('1 submodule has to be updated as well.', { timeout: 15_000 });
  await bar(page).getByRole('button', { name: 'Not now' }).click();
  await expect(bar(page)).toHaveCount(0);
  moved(repo, versions[2]!);
  await expect(bar(page)).toBeVisible({ timeout: 15_000 });

  // The commits came with the first download, so nobody has to be asked.
  await page.getByRole('button', { name: 'Submodules, show all' }).click();
  await expect(dialog(page)).toContainText('2 commits older than recorded');
  await check(page, `submodules-list-${ui}`);
  await dialog(page).getByRole('button', { name: 'Update 1 submodule' }).click();
  await expect(dialog(page)).toContainText('Goes 2 commits forward');
  await expect(dialog(page)).toContainText('Nothing goes online');
  await check(page, `submodules-forward-${ui}`);
  await agree(page, 'Update 1');
  await expect(dialog(page)).toContainText('As recorded');
  expect(inside.git('rev-parse', 'HEAD')).toBe(versions[2]);
  await page.keyboard.press('Escape');
  await expect(bar(page)).toHaveCount(0);
});

test('asks again if the project names another server meanwhile', async ({ page, world, ui }) => {
  const { repo, inside } = shop(world);
  await open(page, world, [repo]);
  await bar(page).getByRole('button', { name: 'Download…' }).click();
  await expect(dialog(page)).toContainText('Contacts: github.com');
  declare(repo, 'icons', PLACE, 'git@example.org:ann/icons.git');
  await agree(page, 'Update 1');
  await expect(dialog(page)).toContainText('Something just changed, so nothing was done');
  await expect(dialog(page)).toContainText('Other server: example.org');
  expect(existsSync(join(inside.path, 'icon.txt'))).toBe(false);
  await check(page, `submodules-again-${ui}`);
  await agree(page, 'Update 1');
  await expect(page.getByText('1 submodule updated')).toBeVisible();
  expect(inside.read('icon.txt')).toBe('version 1\n');
});

test('says what is in the way, and what failed', async ({ page, world, ui }) => {
  const { repo, versions, inside } = shop(world);
  await open(page, world, [repo]);
  await download(page);
  inside.write('icon.txt', 'mine\n');
  declare(repo, 'lost', 'lost', '../nowhere.git');
  note(repo, 'lost', versions[0]!);
  declare(repo, 'bad', 'bad', 'ext::touch bad');
  note(repo, 'bad', versions[0]!);
  moved(repo, versions[1]!);

  await expect(bar(page)).toContainText('1 submodule is not downloaded yet.', { timeout: 15_000 });
  await bar(page).getByRole('button', { name: 'Update…' }).click();
  await expect(dialog(page)).toContainText('1 file in it has uncommitted changes: icon.txt');
  await expect(dialog(page)).toContainText('Its address would start a program');
  await check(page, `submodules-stuck-${ui}`);
  await agree(page, 'Update 1');
  await expect(dialog(page).getByRole('alert')).toBeVisible();
  await check(page, `submodules-failed-${ui}`);
  await agree(page, 'Cancel');
  expect(inside.read('icon.txt')).toBe('mine\n');
  expect(existsSync(join(repo.path, 'bad/bad'))).toBe(false);
});

test('a commit does not take a submodule back by accident', async ({ page, world, ui }) => {
  const { repo, versions, inside } = shop(world);
  await open(page, world, [repo]);
  await download(page);
  moved(repo, versions[2]!);
  repo.write('menu.txt', 'stew\n');
  await openView(page, 'Changes');
  await expect(page.getByRole('list', { name: 'Not staged' })).toContainText('图 标', { timeout: 15_000 });
  await page.getByRole('button', { name: 'Stage all' }).click();
  await page.getByLabel('Commit message').fill('feat: stew');
  await page.getByRole('button', { name: /^Commit( \d+ files?)?$/ }).last().click();
  await expect(dialog(page)).toContainText(`${PLACE} goes 2 commits back`);
  await check(page, `submodules-turn-${ui}`);

  // First what most people want: the submodule follows, and nothing is committed.
  await agree(page, 'Next');
  await expect(dialog(page)).toContainText('Goes 2 commits forward');
  await agree(page, 'Update 1');
  await expect(page.getByText('1 submodule updated')).toBeVisible();
  expect(inside.git('rev-parse', 'HEAD')).toBe(versions[2]);
  await expect(page.getByLabel('Commit message')).toHaveValue('feat: stew');
  await page.getByRole('button', { name: /^Commit( \d+ files?)?$/ }).last().click();
  await expect(page.getByText('Committed', { exact: true })).toBeVisible();
  expect(repo.git('rev-parse', `HEAD:${PLACE}`)).toBe(versions[2]);

  // On purpose, it works as well.
  inside.git('checkout', '-q', versions[1]!);
  await page.getByRole('button', { name: 'Stage all' }).click();
  await page.getByLabel('Commit message').fill('fix: older icons');
  await page.getByRole('button', { name: /^Commit( \d+ files?)?$/ }).last().click();
  await dialog(page).getByLabel('Commit anyway').check();
  await agree(page, 'Next');
  await expect.poll(() => repo.git('rev-parse', `HEAD:${PLACE}`)).toBe(versions[1]);
});

test('what is changed inside a submodule is not staged or thrown away outside', async ({ page, world }) => {
  const { repo, versions, inside } = shop(world);
  await open(page, world, [repo]);
  await download(page);
  inside.write('icon.txt', 'mine\n');
  await openView(page, 'Changes');
  const undo = page.getByRole('button', { name: `Discard changes in ${PLACE}` });
  await expect(undo).toBeVisible({ timeout: 15_000 });
  await expect(page.getByRole('button', { name: `Stage ${PLACE}` })).toHaveCount(0);
  await page.getByRole('button', { name: 'Stage all' }).click();
  await expect(page.getByText('Changes inside a submodule are committed there')).toBeVisible();
  await undo.click();
  await expect(dialog(page)).toContainText('1 file in it has uncommitted changes: icon.txt');
  const close = dialog(page).getByRole('button', { name: 'Close', exact: true });
  await expect(close).toHaveText('');
  await expect(close).toHaveAttribute('data-close', 'true');
  await close.click();
  expect(inside.read('icon.txt')).toBe('mine\n');

  // With another commit open, it goes back to the recorded one.
  inside.git('checkout', '-q', '--', '.');
  inside.git('checkout', '-q', versions[1]!);
  await undo.click();
  await expect(dialog(page)).toContainText('Goes 1 commit back');
  await agree(page, 'Update 1');
  // The message about the download can still be there, with the same words.
  await expect.poll(() => inside.git('rev-parse', 'HEAD')).toBe(versions[0]);
});

test('discarding a folder asks about its files first, and then about the submodule in it', async ({ page, world }) => {
  const { repo, versions, inside } = shop(world);
  await open(page, world, [repo]);
  await download(page);
  inside.git('checkout', '-q', versions[1]!);
  const folder = PLACE.split('/')[0]!;
  repo.write(`${folder}/note.txt`, 'mine\n');
  await openView(page, 'Changes');
  await page.getByRole('button', { name: 'Folders', exact: true }).click();
  const row = page.getByRole('tree', { name: 'Not staged' }).getByRole('treeitem', { name: new RegExp(`^${folder}`) }).first();
  await expect(row).toContainText('2', { timeout: 15_000 });
  await row.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Discard changes' }).click();
  await expect(dialog(page)).toContainText('Discard the changes in 1 file?');
  await expect(dialog(page)).toContainText('1 submodule is in there as well. You are asked about it afterwards.');
  await agree(page, 'Discard changes');
  await expect(dialog(page)).toContainText('Goes 1 commit back');
  expect(() => repo.read(`${folder}/note.txt`)).toThrow();
  expect(inside.git('rev-parse', 'HEAD')).toBe(versions[1]);
  await agree(page, 'Update 1');
  await expect.poll(() => inside.git('rev-parse', 'HEAD')).toBe(versions[0]);
});

test('is in the menu of a project that has some', async ({ page, world }) => {
  const { repo } = shop(world);
  const plain = world.repo('plain');
  plain.write('a.txt', 'a\n');
  plain.commit('feat: start');
  await open(page, world, [repo, plain]);
  await page.getByRole('button', { name: /^plain/ }).first().click({ button: 'right' });
  await expect(page.getByRole('menuitem', { name: 'Worktrees' })).toBeVisible();
  await expect(page.getByRole('menuitem', { name: 'Submodules' })).toHaveCount(0);
  await expect(page.getByRole('menuitem', { name: 'Add a submodule' })).toBeVisible();
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: /^shop/ }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Submodules' }).click();
  await expect(dialog(page)).toContainText('Not downloaded');
});

for (const look of [
  { name: 'phone', width: 320, height: 640, scheme: 'dark' as const, language: 'de' as const },
  { name: 'half', width: 860, height: 700, scheme: 'dark' as const, language: 'zh-CN' as const },
]) {
  test(`fits on a ${look.name} screen`, async ({ page, world, ui }) => {
    const { repo, versions } = shop(world);
    // The settings of the user can lead somewhere else than the project says.
    const config = join(world.folder, 'gitconfig');
    const ssh = join(world.folder, 'ssh');
    const instead = '[url "http://mirror.example.net/"]\n\tinsteadOf = https://example.com/\n';
    writeFileSync(config, `[user]\n\tname = Ann\n\temail = ann@example.com\n[core]\n\tsshCommand = ${ssh}\n${instead}`);
    const long = 'packages/with-a-rather-long-name/and-another-folder/vendor';
    declare(repo, 'long', long, 'https://example.com/a-team-with-a-long-name/a-repository-with-a-long-name.git');
    note(repo, long, versions[1]!);
    declare(repo, 'bad', 'bad', 'ext::touch bad');
    note(repo, 'bad', versions[0]!);
    repo.git('commit', '-q', '-m', 'feat: more');
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize(look);
    await open(page, world, [repo]);
    await speak(page, look.language);
    const name = (step: string) => `submodules-${look.name}-${step}-${ui}`;
    await expect(bar(page)).toBeVisible();
    await check(page, name('bar'));
    await page.getByRole('button', { name: /^(子模块，查看全部|Submodule, alle ansehen)$/ }).click();
    await expect(dialog(page)).toContainText('mirror.example.net');
    await check(page, name('list'));
    await dialog(page).locator('.submodules-head button').last().click();
    // The one with the bad address is listed, too, with the reason.
    await expect(dialog(page).locator('.submodules-list > li')).toHaveCount(3);
    await check(page, name('update'));
  });
}
