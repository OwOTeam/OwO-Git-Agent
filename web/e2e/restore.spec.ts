import { check } from './checks';
import { agree, diverged, expect, open, openView, restore, test } from './world';

test('a backup compares the current branch with the destination including files leaving the folder', async ({ page, world, ui }) => {
  const repo = world.repo('code');
  repo.write('menu.txt', 'old\n');
  repo.write('return.txt', 'gone\n');
  repo.commit('old state');
  const id = repo.git('rev-parse', 'HEAD');
  repo.git('update-ref', 'refs/owo-backup/1798000000000/merge/main', id);
  repo.git('rm', 'return.txt');
  repo.write('menu.txt', 'new\n');
  repo.write('notes.txt', 'only after merging\n');
  repo.write('src/cart.txt', 'cart\n');
  repo.commit('new state');
  await open(page, world, [repo]);
  await restore(page, ui, 'Before a merge into main');
  const question = page.getByRole('dialog');
  const gone = question.getByRole('list', { name: 'Removed only from this folder' });
  await expect(gone.getByRole('listitem')).toHaveText(['notes.txt', 'src/cart.txt']);
  await expect(question.getByRole('list', { name: 'Added', exact: true })).toContainText('return.txt');
  await expect(question.getByRole('list', { name: 'Modified', exact: true })).toContainText('menu.txt');
  await agree(page, 'Cancel');
  const effects = page.getByRole('list', { name: 'Files changed by restoring' });
  await effects.getByText('notes.txt').click();
  await expect(page.locator('.diff').filter({ hasText: 'only after merging' })).toBeVisible();
  expect(repo.git('status', '--porcelain')).toBe('');
});

test('a discarded part excludes unrelated staged work and blocks newer changes before asking', async ({ page, world, ui }) => {
  const repo = world.repo('code');
  repo.write('menu.txt', 'old\n');
  repo.commit('start');
  repo.write('menu.txt', 'staged\n');
  repo.write('unrelated.txt', 'other\n');
  repo.git('add', '--all');
  repo.write('menu.txt', 'staged\nwork\n');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Discard changes in menu.txt' }).click();
  await agree(page, 'Discard changes');
  await expect.poll(() => repo.read('menu.txt')).toBe('staged\n');
  repo.git('restore', '--staged', '--', 'menu.txt');
  await restore(page, ui, 'Discarded changes main');
  const notice = page.locator('.on-top');
  await expect(notice).toContainText('Restoring would overwrite changes in these files');
  await expect(notice).toContainText('menu.txt');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  const files = page.locator('.path-list').filter({ hasText: 'menu.txt' });
  await expect(files).toContainText('+1 −0');
  await expect(files).not.toContainText('unrelated.txt');
  expect(repo.read('menu.txt')).toBe('staged\n');
  expect(repo.git('diff', '--cached', '--name-only')).toBe('unrelated.txt');
});

test('abort warns about an unstaged resolution and links back to the remaining changes', async ({ page, world }) => {
  const repo = diverged(world);
  expect(() => repo.git('cherry-pick', 'main')).toThrow();
  repo.write('greeting.txt', 'resolved by hand\n');
  repo.git('add', '--', 'greeting.txt');
  repo.git('restore', '--staged', '--', 'greeting.txt');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Abort', exact: true }).click();
  const question = page.getByRole('dialog');
  await expect(question.getByRole('list', { name: 'Changes remaining after abort' })).toContainText('greeting.txt');
  await agree(page, 'Abort');
  const notice = page.locator('.on-top');
  await expect(notice).toContainText('Aborted, check the remaining changes');
  await expect(notice).toContainText('greeting.txt');
  await expect(notice).not.toContainText('Everything is as before');
  await openView(page, 'History');
  await notice.getByRole('button', { name: 'Show these changes' }).click();
  await expect(page.getByRole('region', { name: 'Changes in greeting.txt' })).toContainText('resolved by hand');
  expect(repo.read('greeting.txt')).toBe('resolved by hand\n');
});

test('aborting with no resolved conflicts uses the plain wording and keeps restore near files in glass', async ({ page, world, ui }) => {
  const repo = diverged(world);
  expect(() => repo.git('cherry-pick', 'main')).toThrow();
  await page.setViewportSize({ width: 860, height: 720 });
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Abort', exact: true }).click();
  const question = page.getByRole('dialog');
  await expect(question).toContainText('Files in conflict go back to how they were before.');
  await expect(question).not.toContainText('Conflicts you already resolved in this run are lost.');
  await agree(page, 'Cancel');

  if (ui === 'glass') {
    repo.git('cherry-pick', '--abort');
    repo.git('update-ref', 'refs/owo-backup/1798000000000/merge/topic', repo.git('rev-parse', 'HEAD'));
    await page.reload();
    await openView(page, 'Branches and backups');
    await page.getByRole('button', { name: 'Backups' }).click();
    await page.getByRole('button', { name: /Before a merge into topic/ }).click();
    const restoreBtn = page.locator('.right .pane').getByRole('button', { name: 'Restore' });
    await expect(restoreBtn).toBeVisible();
    await expect(page.locator('.right .foot')).toHaveCount(0);
    await check(page, `${ui}-restore-beside-files`);
  }
});
