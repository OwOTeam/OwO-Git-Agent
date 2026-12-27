import type { Page } from '@playwright/test';
import { renameSync } from 'node:fs';
import { join } from 'node:path';
import { check, colourOf } from './checks';
import { agree, call, expect, open, openView, speak, test, type World } from './world';

const LONG = 'release/2026/the-one-with-a-name-that-does-not-fit-beside-anything';

const list = (page: Page, name = 'Tags') => page.getByRole('list', { name, exact: true });
const row = (page: Page, tag: string) => list(page).getByRole('listitem').filter({ has: page.getByText(tag, { exact: true }) });
const dialog = (page: Page) => page.getByRole('dialog').last();

async function tags(page: Page, ui: string, view = 'Branches and backups', name = 'Tags') {
  await openView(page, view);
  if (ui === 'glass') await page.getByRole('button', { name, exact: true }).click();
}

/** One tag of every kind, and one whose commit is not on this computer. */
function shop(world: World) {
  const repo = world.repo('shop');
  const remote = join(world.folder, 'remote.git');
  repo.write('a.txt', '1\n');
  repo.commit('feat: first');
  repo.git('tag', 'v0.9');
  repo.git('tag', 'v1.0');
  repo.git('tag', 'v1.2');
  repo.git('clone', '-q', '--bare', '.', remote);
  repo.git('remote', 'add', 'origin', remote);
  repo.git('--git-dir', remote, 'tag', 'v2.0', repo.git('--git-dir', remote, '-c', 'user.name=Bea', '-c', 'user.email=bea@example.com', 'commit-tree', '-m', 'feat: theirs', 'HEAD^{tree}'));
  repo.write('a.txt', '2\n');
  repo.commit('feat: second');
  repo.git('tag', '-d', 'v0.9');
  repo.git('tag', '-f', 'v1.2');
  repo.git('tag', LONG);
  repo.git('tag', 'v1.1');
  return { repo, remote };
}

test('shows where every tag is, and syncs only what is ticked', async ({ page, world, ui }) => {
  const { repo, remote } = shop(world);
  await open(page, world, [repo]);
  await tags(page, ui);
  // Nothing has to be opened to see it, and it has a picture and words.
  for (const [tag, state, colour] of [
    ['v1.0', 'In sync', 'grey'],
    ['v1.1', 'Only here', 'orange'],
    ['v0.9', 'Only on the server', 'orange'],
    ['v2.0', 'Only on the server', 'orange'],
    ['v1.2', 'Different', 'red'],
  ] as const) {
    const label = row(page, tag).getByText(state, { exact: true });
    await expect(label).toBeVisible();
    await expect(label.locator('svg')).toBeVisible();
    expect(await colourOf(label), tag).toBe(colour);
  }
  await expect(row(page, 'v0.9')).toContainText('feat: first');
  await expect(row(page, 'v2.0')).toContainText('Not on this computer');
  await expect(page.getByText(/^Checked with the server/)).toBeVisible();

  // The sentence above the list. A number shows only those.
  const count = page.getByRole('button', { name: '2 not pushed yet' });
  for (const part of ['1 in sync', '2 not on this computer', '1 different']) {
    await expect(page.getByRole('button', { name: part })).toBeVisible();
  }
  await count.click();
  await expect(count).toHaveAttribute('aria-pressed', 'true');
  await expect(list(page).getByRole('listitem')).toHaveCount(2);
  await page.getByRole('button', { name: 'Show all 6' }).click();
  await expect(list(page).getByRole('listitem')).toHaveCount(6);

  await page.getByRole('button', { name: 'Sync tags' }).click();
  // Nothing is chosen for the user, and what differs cannot be.
  await expect(dialog(page).getByRole('checkbox', { checked: true })).toHaveCount(0);
  await expect(dialog(page).getByRole('checkbox', { name: 'v1.2' })).toHaveCount(0);
  await expect(dialog(page).getByRole('button', { name: 'Sync selected' })).toBeDisabled();
  await expect(dialog(page).getByRole('button', { name: 'Sync selected' })).toHaveAccessibleDescription('Select tags to sync first');
  const fetched = dialog(page).getByRole('group', { name: 'To fetch' });
  await fetched.getByRole('checkbox', { name: 'All 2' }).check();
  await fetched.getByRole('checkbox', { name: 'v2.0' }).uncheck();
  await expect(fetched.getByRole('checkbox', { name: 'All 2' })).not.toBeChecked();
  await dialog(page).getByRole('checkbox', { name: 'v1.1' }).check();
  await dialog(page).getByRole('button', { name: 'Sync 2 selected' }).click();
  await expect(dialog(page)).toContainText('Fetch the tag v0.9?');
  await agree(page, 'Fetch');
  await expect(dialog(page)).toContainText('Push the tag v1.1?');
  await agree(page, 'Push');
  await expect(dialog(page)).toContainText('v1.1 is not signed. Push it anyway?');
  await agree(page, 'Push unsigned');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(row(page, 'v1.1').getByText('In sync')).toBeVisible();
  await expect(row(page, 'v0.9').getByText('In sync')).toBeVisible();
  expect(repo.git('tag', '--list', 'v*').split('\n')).toEqual(['v0.9', 'v1.0', 'v1.1', 'v1.2']);
  const there = repo.git('--git-dir', remote, 'tag', '--list');
  expect(there.split('\n')).toEqual(['v0.9', 'v1.0', 'v1.1', 'v1.2', 'v2.0']);

  // One at a time works as well.
  if (ui === 'glass') await row(page, 'v2.0').getByRole('button').first().click();
  await page.getByRole('button', { name: 'Fetch v2.0' }).click();
  await agree(page, 'Fetch');
  await expect(row(page, 'v2.0').getByText('In sync')).toBeVisible();
  expect(repo.git('log', '-1', '--format=%s', 'v2.0')).toBe('feat: theirs');
});

test('explains a tag that differs, and never moves it', async ({ page, world, ui }) => {
  const { repo } = shop(world);
  await open(page, world, [repo]);
  await tags(page, ui);
  if (ui === 'glass') await row(page, 'v1.2').getByRole('button').first().click();
  const note = page.locator('.tag-sides');
  await expect(note).toContainText('The same name marks a different commit on each side');
  await expect(note).toContainText(`Here ${repo.git('rev-parse', 'v1.2').slice(0, 8)} feat: second`);
  await expect(note).toContainText(`Server ${repo.git('rev-parse', 'v1.0').slice(0, 8)} feat: first`);
  await expect(page.getByRole('button', { name: 'Push v1.2' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Fetch v1.2' })).toHaveCount(0);
  await note.getByRole('button', { name: 'Compare the two commits' }).click();
  await expect(dialog(page)).toContainText('1 changed file');
  await dialog(page).getByRole('button', { name: 'Close' }).click();

  // The way to the one on the server that the text describes.
  await page.getByRole('button', { name: 'Delete v1.2' }).click();
  await agree(page, 'Delete');
  await expect(row(page, 'v1.2').getByText('Only on the server')).toBeVisible();
  if (ui === 'glass') await row(page, 'v1.2').getByRole('button').first().click();
  await page.getByRole('button', { name: 'Fetch v1.2' }).click();
  await agree(page, 'Fetch');
  await expect(row(page, 'v1.2').getByText('In sync')).toBeVisible();
  expect(repo.git('rev-parse', 'v1.2')).toBe(repo.git('rev-parse', 'v1.0'));
});

test('says when the server did not answer and explains why tags cannot be pushed without one', async ({ page, world, ui }) => {
  const { repo, remote } = shop(world);
  const plain = world.repo('plain');
  plain.write('a.txt', '1\n');
  plain.commit('feat: start');
  plain.git('tag', 'v1');
  await open(page, world, [repo, plain]);
  await tags(page, ui);
  await expect(row(page, 'v1.0').getByText('In sync')).toBeVisible();
  renameSync(remote, `${remote}.away`);
  await page.getByRole('button', { name: 'Check again' }).click();
  await expect(page.getByText('Could not check the tags on the server')).toBeVisible();
  await expect(page.getByText(/^This list shows the last answer/)).toBeVisible();
  await expect(row(page, 'v1.0').getByText('In sync')).toBeVisible();
  // Nothing can be sent or fetched now, so nothing is offered for all of them.
  await expect(page.getByRole('button', { name: 'Sync tags' })).toHaveCount(0);
  await check(page, `${ui}-tags-unanswered`);
  renameSync(`${remote}.away`, remote);
  await page.getByRole('button', { name: 'Try again' }).click();
  await expect(page.getByText(/^Checked with the server/)).toBeVisible();

  // It never answered: that is said, and not that everything is only here.
  repo.git('remote', 'set-url', 'origin', join(world.folder, 'nowhere.git'));
  await page.getByRole('button', { name: 'Check again' }).click();
  await expect(page.getByText(/^It has never answered before/)).toBeVisible();
  await expect(row(page, 'v1.1').getByText('Not checked')).toBeVisible();

  await page.getByRole('navigation').getByRole('button', { name: /^plain/ }).click();
  await tags(page, ui);
  const answered = await call(page, 'GET', `/projects/${(await call(page, 'GET', '/projects')).projects.find((it: { name: string }) => it.name === 'plain').id}/tags/remote`);
  expect(answered).toEqual({ remote: null, tags: [], checked_at: null, problem: null });
  await expect(row(page, 'v1')).toBeVisible();
  const push = page.getByRole('button', { name: 'Push v1', exact: true });
  await expect(push).toBeDisabled();
  await expect(push).toHaveAccessibleDescription('No remote yet. Create or add one on the GitHub page');
  await row(page, 'v1').click({ button: 'right' });
  const pushFromMenu = page.getByRole('menuitem', { name: 'Push', exact: true });
  await expect(pushFromMenu).toBeDisabled();
  await expect(pushFromMenu).toHaveAccessibleDescription('No remote yet. Create or add one on the GitHub page');
  await expect(page.getByRole('group', { name: 'Compared with the server' })).toHaveCount(0);
  await expect(page.getByText('Only here')).toHaveCount(0);
});

test('asks which remote is meant, and asks the server again when remotes change', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: first');
  repo.git('tag', 'v1.0');
  const [mine, theirs] = ['mine', 'theirs'].map((name) => join(world.folder, `${name}.git`)) as [string, string];
  repo.git('clone', '-q', '--bare', '.', mine);
  repo.git('tag', 'v1.1');
  repo.git('clone', '-q', '--bare', '.', theirs);
  await open(page, world, [repo]);
  await tags(page, ui);
  await expect(row(page, 'v1.1')).toBeVisible();
  const compared = page.getByRole('group', { name: 'Compared with the server' });
  await expect(compared).toHaveCount(0);

  // Added somewhere else, for example in a terminal.
  const look = () => page.evaluate(() => window.dispatchEvent(new Event('focus')));
  repo.git('remote', 'add', 'mine', mine);
  await look();
  await expect(compared.getByText('Compared with mine')).toBeVisible();
  await expect(row(page, 'v1.1').getByText('Only here')).toBeVisible();

  repo.git('remote', 'add', 'theirs', theirs);
  await look();
  const which = compared.getByRole('combobox', { name: /^This project has several remotes/ });
  await expect(which).toBeVisible();
  if (ui === 'glass') await row(page, 'v1.1').getByRole('button').first().click();
  const push = page.getByRole('button', { name: 'Push v1.1', exact: true });
  await expect(push).toBeDisabled();
  await expect(push).toHaveAccessibleDescription('Choose a remote first');
  await expect(page.getByText('Only here')).toHaveCount(0);
  await check(page, `${ui}-tags-which-remote`);
  await which.selectOption('theirs');
  await expect(row(page, 'v1.1').getByText('In sync')).toBeVisible();
  await compared.getByRole('combobox', { name: 'Compare with' }).selectOption('mine');
  await expect(row(page, 'v1.1').getByText('Only here')).toBeVisible();
  await check(page, `${ui}-tags-other-remote`);

  // Remembered, and what is sent goes there.
  await page.reload();
  await tags(page, ui);
  await expect(compared.getByRole('combobox', { name: 'Compare with' })).toHaveValue('mine');
  if (ui === 'glass') await row(page, 'v1.1').getByRole('button').first().click();
  await page.getByRole('button', { name: 'Push v1.1' }).click();
  await expect(dialog(page).getByText(mine)).toBeVisible();
  await agree(page, 'Push');
  await agree(page, 'Push unsigned');
  await expect(row(page, 'v1.1').getByText('In sync')).toBeVisible();
  expect(repo.git('--git-dir', mine, 'tag')).toBe('v1.0\nv1.1');

  // Another address is another server.
  repo.git('remote', 'set-url', 'mine', join(world.folder, 'nowhere.git'));
  await look();
  await expect(page.getByText(/^It has never answered before/)).toBeVisible();
});

test('looks right in every language and width', async ({ page, world, ui }) => {
  test.slow();
  const { repo, remote } = shop(world);
  // With a second one, there is a choice above the list.
  repo.git('remote', 'add', 'a-remote-with-a-name-that-is-longer-than-a-phone-is-wide', remote);
  await open(page, world, [repo]);
  const words = {
    en: { view: 'Branches and backups', tags: 'Tags', sync: 'Sync tags', cancel: 'Cancel', back: 'Back' },
    'zh-CN': { view: '分支与备份', tags: '标签', sync: '同步标签', cancel: '取消', back: '返回' },
    de: { view: 'Branches und Sicherungen', tags: 'Tags', sync: 'Tags abgleichen', cancel: 'Abbrechen', back: 'Zurück' },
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
    await tags(page, ui, texts.view, texts.tags);
    const names = list(page, texts.tags);
    await expect(names.getByRole('listitem')).toHaveCount(6);
    await names.scrollIntoViewIfNeeded();
    await check(page, `${ui}-tags-${language}-${width}`);
    if (ui === 'glass') {
      await names.getByRole('listitem').filter({ hasText: 'v1.2' }).getByRole('button').first().click();
      await expect(page.locator('.tag-sides')).toBeVisible();
      await check(page, `${ui}-tag-differs-${language}-${width}`);
      if (width < 1000) await page.getByRole('button', { name: texts.back }).click();
    } else {
      await page.locator('.tag-sides').scrollIntoViewIfNeeded();
      await check(page, `${ui}-tag-differs-${language}-${width}`);
    }
    await page.getByRole('button', { name: texts.sync }).click();
    await dialog(page).getByRole('checkbox').nth(1).check();
    await check(page, `${ui}-tag-window-${language}-${width}`);
    await dialog(page).getByRole('button', { name: texts.cancel }).click();
  }
});
