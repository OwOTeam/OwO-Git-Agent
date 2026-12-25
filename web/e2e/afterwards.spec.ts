import { rmSync } from 'node:fs';
import { join } from 'node:path';
import { agree, expect, open, openView, test } from './world';

/** What an action leaves behind: what is written, said and shown when it is over. */

test('the message of the last commit goes away again with the tick', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.commit('feat: first');
  repo.write('a.txt', '2\n');
  await open(page, world, [repo]);
  const message = page.getByLabel('Commit message');
  const amend = page.getByLabel(/amend/i);
  await amend.check();
  await expect(message).toHaveValue('feat: first');
  await amend.uncheck();
  await expect(message).toHaveValue('');

  // What the user has written on it stays.
  await amend.check();
  await expect(message).toHaveValue('feat: first');
  await message.fill('feat: first, with a test');
  await amend.uncheck();
  await expect(message).toHaveValue('feat: first, with a test');

  // The borrowed text is no draft for a new commit.
  await message.fill('');
  await amend.check();
  await expect(message).toHaveValue('feat: first');
  await page.reload();
  await expect(message).toHaveValue('');
});

test('a revert that stops says so, and not that the next commit stops', async ({ page, world }) => {
  const repo = world.repo('code');
  for (const text of ['one', 'two', 'three']) {
    repo.write('a.txt', `${text}\n`);
    repo.commit(`feat: ${text}`);
  }
  await open(page, world, [repo]);
  await openView(page, 'History');
  const row = page.getByRole('list', { name: 'History' }).getByRole('listitem').filter({ hasText: 'feat: two' });
  await row.click({ button: 'right' });
  await page.getByRole('menu').getByRole('menuitem', { name: /revert/ }).click();
  await agree(page, 'Undo with a new commit (revert)');
  const said = page.locator('.on-top');
  await expect(said).toContainText('There are conflicts to resolve');
  await expect(said).not.toContainText('The next commit');
});

test('a message about a failure goes when the same action works', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  await open(page, world, [repo]);
  // As if another Git were at work.
  repo.write('.git/index.lock', '');
  const stage = page.getByRole('button', { name: 'Stage all' });
  await stage.click();
  const failed = page.getByText('Another Git program is working in this repository', { exact: false });
  await expect(failed).toBeVisible();
  rmSync(join(repo.path, '.git/index.lock'));
  await stage.click();
  await expect(page.getByRole('button', { name: 'Unstage all' })).toBeVisible();
  await expect(failed).toBeHidden();
});
