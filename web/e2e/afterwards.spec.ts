import { rmSync } from 'node:fs';
import { join } from 'node:path';
import { settled } from './checks';
import { widths } from './phones';
import { agree, expect, open, openView, restore, test } from './world';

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
  await agree(page, 'Start reverting and resolve conflicts');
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

test('thousands of new files do not stop the window', async ({ page, world }) => {
  // The browser arranges a thousand rows, which takes long while other tests run beside it.
  test.slow();
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.commit('init');
  for (let at = 0; at < 3000; at++) repo.write(`bulk/${at}.txt`, 'x\n');
  await open(page, world, [repo]);
  const list = page.getByRole('list', { name: 'Not staged' });
  await expect(list.getByRole('listitem')).toHaveCount(500);
  await page.getByRole('button', { name: 'Show more, 2500 left' }).click();
  await expect(list.getByRole('listitem')).toHaveCount(1000);

  // Nothing has changed, so nothing is drawn again.
  const row = list.getByRole('listitem').first();
  await row.evaluate((element) => {
    new MutationObserver(() => (element.dataset.touched = 'yes')).observe(element.parentElement!, { childList: true, subtree: true, attributes: true });
  });
  await page.waitForResponse((answer) => answer.url().endsWith('/status'));
  await page.waitForResponse((answer) => answer.url().endsWith('/status'));
  await expect(row).not.toHaveAttribute('data-touched');

  // All of them, and not only those that are shown.
  await page.getByRole('button', { name: 'Stage all' }).click({ timeout: 5000 });
  await expect(page.getByRole('button', { name: 'Commit 3000 files' })).toBeVisible({ timeout: 15_000 });

  // The same in the tree. What is found by its name is there, however far down it is.
  const tree = page.getByRole('tree', { name: 'Files of code' });
  await tree.getByRole('treeitem', { name: 'bulk' }).click();
  await expect(tree.getByRole('treeitem')).toHaveCount(500);
  await page.getByRole('searchbox', { name: 'Find a file' }).fill('bulk/2999');
  await tree.getByRole('treeitem', { name: 'bulk/2999.txt' }).click();
  await page.getByRole('searchbox', { name: 'Find a file' }).fill('');
  await expect(tree.getByRole('treeitem', { name: '2999.txt', selected: true })).toBeVisible();
});

test('a message does not cover the menu that was opened', async ({ page, world, ui }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.commit('init');
  repo.write('.git/index.lock', '');
  repo.write('a.txt', '2\n');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Stage all' }).click();
  await expect(page.getByRole('alert')).toBeVisible();
  if (ui === 'glass') await page.getByRole('button', { name: 'More ways to sync' }).click();
  else {
    await page.setViewportSize({ width: 390, height: 700 });
    await page.locator('.more-views > button').click();
  }
  const menu = page.getByRole('menu');
  await expect(menu).toBeVisible();
  // In glass it grows out of its button.
  await settled(page);
  const covered = await menu.evaluate((element) => {
    const box = element.getBoundingClientRect();
    const onTop = (x: number, y: number) => element.contains(document.elementFromPoint(x, y));
    const [left, right, top, bottom] = [box.left + 12, box.right - 12, box.top + 12, box.bottom - 12];
    return ![onTop(left, top), onTop(right, top), onTop(left, bottom), onTop(right, bottom)].every(Boolean);
  });
  expect(covered).toBe(false);
  await page.keyboard.press('Escape');
  await expect(menu).toHaveCount(0);
});

test('a message leaves the question and its button free', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.commit('init');
  repo.write('.git/index.lock', '');
  repo.write('a.txt', '2\n');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Stage all' }).click();
  await expect(page.getByRole('alert')).toBeVisible();
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await page.getByLabel('Your question').fill('What is new?');
  for (const width of widths([1360, 900, 390])) {
    await page.setViewportSize({ width, height: 700 });
    await expect(page.getByRole('alert')).toBeInViewport({ ratio: 1 });
    await page.getByRole('button', { name: 'Send' }).click({ trial: true, timeout: 3000 });
  }
});

test('a branch that is switched somewhere else is shown everywhere', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  await page.getByRole('tab', { name: 'History' }).click();
  const places = page.getByRole('definition').filter({ hasText: 'Which branches contain it?' });
  await expect(places).toContainText('main');
  repo.git('switch', '-q', '-c', 'elsewhere');
  await expect(places).toContainText('elsewhere', { timeout: 15_000 });
  await expect(page.getByRole('listitem').filter({ hasText: 'feat: start' }).first()).toContainText('elsewhere');
});

test('files in conflict are neither called clean nor offered to be committed', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  repo.write('a.txt', 'mine\n');
  repo.git('stash', 'push', '-q');
  repo.write('a.txt', 'yours\n');
  repo.commit('feat: other');
  // Stops without an operation that could be continued.
  expect(() => repo.git('stash', 'pop', '-q')).toThrow();
  await open(page, world, [repo]);
  await page.getByRole('tab', { name: /^Changes/ }).click();
  await expect(page.getByText('1 file is in conflict')).toBeVisible();
  await expect(page.getByText('Nothing to commit')).toHaveCount(0);

  repo.write('b.txt', 'new\n');
  repo.git('add', 'b.txt');
  await page.getByLabel('Commit message').fill('feat: another file');
  await expect(page.getByText('Resolve the conflicts first, then you can commit.')).toBeVisible();
  await expect(page.locator('button[type=submit]').filter({ hasText: 'Commit' })).toBeDisabled();
});

test('commits without a branch are in the backups after leaving them', async ({ page, world, ui }) => {
  const repo = world.repo('code');
  for (const text of ['one', 'two']) {
    repo.write('a.txt', `${text}\n`);
    repo.commit(`feat: ${text}`);
  }
  repo.git('checkout', '-q', 'HEAD~1');
  repo.write('b.txt', 'loose\n');
  repo.commit('feat: loose');
  const loose = repo.git('rev-parse', 'HEAD');
  await open(page, world, [repo]);
  await openView(page, 'Branches and backups');
  const main = page.getByRole('list', { name: 'On this computer' }).getByRole('listitem').filter({ hasText: 'main' });
  if (ui === 'glass') await main.getByRole('button').first().click();
  await page.getByRole('button', { name: /^Switch/ }).last().click();
  await expect(page.getByRole('dialog')).toContainText('1 commit is no longer on any branch, a backup is kept');
  await agree(page, 'Switch to main');
  await restore(page, ui, 'Commits without a branch');
  const question = page.getByRole('dialog');
  await expect(question).toContainText('These commits come back as a new branch called “recovered”, with a number');
  await question.getByRole('button', { name: 'Restore' }).click();
  await expect(page.getByText('Backup restored')).toBeVisible();
  expect(repo.git('rev-parse', 'recovered')).toBe(loose);
  expect(repo.git('branch', '--show-current')).toBe('main');
});
