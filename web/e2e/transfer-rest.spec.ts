import type { Page } from '@playwright/test';
import { appendFileSync, existsSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Transfer } from '../src/api/transfers';
import { check } from './checks';
import { hosted, signedIn } from './hub';
import { test } from './outside';
import { declare, note } from './samples-submodules';
import { behind, commitLarge, LINE, MEGABYTE } from './slowly';
import { agree, call, expect, open, openView, type World } from './world';

const card = (page: Page) => page.getByRole('region', { name: 'How far it is' });
const message = (page: Page, words: string | RegExp) => page.locator('.toast, .notice').filter({ hasText: words });
const stop = (page: Page) => card(page).getByRole('button', { name: 'Stop', exact: true });

/** Puts the same slow line in front of the local repositories that stand in for GitHub. */
function slowGitHub(world: World, rate = 800_000) {
  const folder = join(world.folder, 'hosted');
  writeFileSync(join(world.folder, 'ssh'), `#!/bin/sh\ncd '${folder}' || exit\nexec '${LINE}' --rate ${rate} "$@"\n`);
  appendFileSync(join(world.folder, 'gitconfig'), '[ssh]\n\tvariant = simple\n');
}

test('shows the first push while publishing a repository on GitHub', async ({ page, world, outside }) => {
  const bare = hosted(world, 'my-shop');
  slowGitHub(world);
  signedIn(world);
  const repo = world.repo('my shop');
  commitLarge(repo, 'catalogue.bin', 6 * MEGABYTE);
  await open(page, world, [repo]);
  await openView(page, 'GitHub');
  await page.getByRole('button', { name: 'Link existing repository' }).click();
  await expect(page.getByRole('dialog')).toContainText('Address of origin');
  await agree(page, 'Cancel');
  await page.getByRole('button', { name: 'New repository', exact: true }).click();
  await expect(page.getByRole('textbox', { name: 'Name' })).toHaveValue('my-shop');
  await page.getByRole('button', { name: 'SSH', exact: true }).click();
  await page.getByRole('button', { name: 'Create and push' }).click();
  await agree(page, 'Create and push');

  await expect(card(page)).toContainText('Uploading to GitHub');
  await expect(card(page)).toContainText(/\d(?:\.\d)? MB uploaded/);
  await expect(card(page)).toContainText('The repository stays on GitHub.');
  await expect(stop(page)).toBeEnabled();
  const result = message(page, 'ann/my-shop is on GitHub');
  await expect(result).toHaveCount(1, { timeout: 15_000 });
  await expect(card(page)).toBeHidden();
  expect(bare.git('rev-parse', 'main')).toBe(repo.git('rev-parse', 'HEAD'));
  expect(outside.hub.calls.filter((line) => line.startsWith('POST /user/repos'))).toHaveLength(1);
});

test('asks the server whether a stopped tag push arrived', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  repo.write('menu.txt', 'soup\n');
  repo.commit('feat: start');
  const { bare } = behind(world, repo, '--rate 1000000');
  commitLarge(repo, 'catalogue.bin', 3 * MEGABYTE);
  repo.git('tag', 'v1.0');

  // The ref is updated when this hook starts. Hold back the answer from Git.
  const received = join(world.folder, 'received');
  const release = join(world.folder, 'release');
  writeFileSync(
    join(bare.path, '.git', 'hooks', 'post-receive'),
    `#!/bin/sh
: > '${received}'
left=300
while [ "$left" -gt 0 ] && [ ! -e '${release}' ]; do
  sleep 0.1
  left=$((left - 1))
done
`,
    { mode: 0o755 },
  );
  try {
    await open(page, world, [repo]);
    await openView(page, 'Branches and backups');
    if (ui === 'glass') await page.getByRole('button', { name: 'Tags', exact: true }).click();
    const tag = page.getByRole('list', { name: 'Tags', exact: true }).getByRole('listitem').filter({
      has: page.getByText('v1.0', { exact: true }),
    });
    await expect(tag.getByText('Only here')).toBeVisible();
    if (ui === 'glass') await tag.getByRole('button').first().click();
    await page.getByRole('button', { name: 'Push v1.0' }).click();
    await agree(page, 'Push');
    await agree(page, 'Push unsigned');

    await expect.poll(() => existsSync(received), { timeout: 15_000 }).toBe(true);
    await expect(card(page)).toContainText('The server is working on it');
    await expect(card(page)).toContainText('the server is asked to check.');
    await stop(page).click();
    const result = message(page, /The push has arrived|Tag v1\.0 pushed/);
    await expect(result).toHaveCount(1, { timeout: 15_000 });
    await expect(result).toContainText('The push has arrived');
    await expect(result).toContainText('The server already had everything when it was cut off.');
    await expect(card(page)).toBeHidden();
    expect(bare.git('rev-parse', 'refs/tags/v1.0')).toBe(repo.git('rev-parse', 'refs/tags/v1.0'));
    await expect.poll(async () => {
      const transfers = (await call(page, 'GET', '/transfers')) as Transfer[];
      return transfers.findLast(({ kind, rehearsal }) => kind === 'tag' && !rehearsal)?.end?.outcome;
    }).toBe('arrived');
    await page.reload();
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    await expect(result).toHaveCount(0);
  } finally {
    writeFileSync(release, '');
  }
});

test('a stopped Wiki download can start again', async ({ page, world, outside: _ }) => {
  const bare = hosted(world, 'shop.wiki');
  slowGitHub(world);
  const wiki = world.repo('wiki-pages');
  wiki.write('Home.md', '# Welcome to the wiki\n');
  commitLarge(wiki, 'catalogue.bin', 4 * MEGABYTE);
  wiki.git('push', '-q', bare.path, 'main');
  const repo = world.repo('shop');
  repo.write('menu.txt', 'soup\n');
  repo.commit('feat: start');
  repo.git('remote', 'add', 'origin', 'git@github.com:ann/shop.git');
  await open(page, world, [repo]);
  await openView(page, 'Wiki');
  await page.getByRole('button', { name: 'GitHub', exact: true }).click();
  const getWiki = page.getByRole('button', { name: 'Get the wiki' });
  await getWiki.click();
  await expect(card(page)).toContainText('Downloading from GitHub');
  await expect(card(page)).toContainText(/\d(?:\.\d)? MB downloaded/);
  await expect(card(page)).toContainText('The next download starts from the beginning.');
  await stop(page).click();
  const stopped = message(page, 'The Wiki download was stopped');
  await expect(stopped).toHaveCount(1);
  await expect(stopped).toContainText('The download was discarded. You can start again.');
  await expect(card(page)).toBeHidden();
  const welcome = page.getByRole('heading', { name: 'Welcome to the wiki' });
  await expect(welcome).toHaveCount(0);
  await getWiki.click();
  await expect(welcome).toBeVisible({ timeout: 15_000 });
  await expect(card(page)).toBeHidden();
  await expect(message(page, 'Both sides are the same')).toHaveCount(1);
});

test('shows which submodule is being updated in the confirmation window', async ({ page, world, outside: _, ui }) => {
  const small = hosted(world, 'first');
  const large = hosted(world, 'second');
  slowGitHub(world, 500_000);
  const source = world.repo('submodule-src');
  source.write('mark.txt', 'found\n');
  source.commit('feat: first');
  const one = source.git('rev-parse', 'HEAD');
  source.git('push', '-q', small.path, 'main');
  commitLarge(source, 'catalogue.bin', 6 * MEGABYTE);
  const two = source.git('rev-parse', 'HEAD');
  source.git('push', '-q', large.path, 'main');

  const repo = world.repo('shop');
  repo.git('remote', 'add', 'origin', 'git@github.com:ann/shop.git');
  declare(repo, 'first', 'libs/first', '../first.git');
  declare(repo, 'second', 'libs/second', '../second.git');
  note(repo, 'libs/first', one);
  note(repo, 'libs/second', two);
  repo.git('commit', '-q', '-m', 'feat: add two submodules');

  await open(page, world, [repo]);
  await page.locator('.submodule-bar').getByRole('button', { name: 'Download…' }).click();
  await agree(page, 'Update 2');
  await expect(card(page)).toContainText('Submodule 2 of 2');
  await expect(page.getByRole('dialog').getByRole('region', { name: 'How far it is' })).toBeVisible();
  await expect(card(page)).toContainText('Downloading');
  await expect(card(page)).toContainText('The update is already changing files and will run to the end.');
  await expect(stop(page)).toHaveCount(0);
  await check(page, `${ui}-submodule-transfer`);

  await expect(message(page, '2 submodules updated')).toHaveCount(1, { timeout: 15_000 });
  await expect(card(page)).toBeHidden();
  expect(repo.git('-C', 'libs/first', 'rev-parse', 'HEAD')).toBe(one);
  expect(repo.git('-C', 'libs/second', 'rev-parse', 'HEAD')).toBe(two);
});

test('linking an existing GitHub repository does not publish or push', async ({ page, world, outside }) => {
  signedIn(world);
  const remote = hosted(world, 'shop');
  const repo = world.repo('local');
  repo.write('local.txt', 'mine');
  repo.commit('local work');
  await open(page, world, [repo]);
  await openView(page, 'GitHub');
  await page.getByRole('button', { name: 'Link existing repository' }).click();
  await page.getByRole('dialog').getByLabel('Address').fill('git@github.com:ann/shop.git');
  await agree(page, 'Add a remote');
  await expect(page.getByRole('group', { name: 'Parts of GitHub' })).toBeVisible();
  expect(repo.git('remote', 'get-url', 'origin')).toBe('git@github.com:ann/shop.git');
  expect(outside.hub.created).toBeNull();
  expect(remote.git('branch', '--list')).toBe('');
});
