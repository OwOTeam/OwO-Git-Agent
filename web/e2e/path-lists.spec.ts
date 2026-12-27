import type { Page } from '@playwright/test';
import { check, movedMeanwhile } from './checks';
import { expect, open, openView, test } from './world';

const search = (page: Page) => page.getByRole('searchbox', { name: 'Find in this list' });
const ignoreRules = async (page: Page) => {
  await page.getByRole('button', { name: /^shop/ }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Rules for ignored files' }).click();
  return page.getByRole('dialog', { name: /^Rules for ignored files/ });
};

test('rules search by path and keep local and global rules at the top', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  for (let at = 0; at < 9; at++) repo.write(`apps/part-${at}/.gitignore`, `# part ${at}\napp.tmp\n`);
  repo.write('.gitignore', '# project\n');
  repo.commit('chore: rules');
  await open(page, world, [repo]);
  const dialog = await ignoreRules(page);
  const fixed = dialog.getByRole('list', { name: 'Other rule files' }).getByRole('button');
  await expect(fixed).toHaveText([/Only on this computer/, /All of your projects/]);
  const query = dialog.getByRole('searchbox', { name: 'Find in this list' });
  await query.fill('PART-8 gitignore');
  const list = dialog.getByRole('list', { name: 'Project rules' });
  await expect(list.getByRole('listitem')).toHaveCount(1);
  await expect(list.getByRole('button')).toContainText('1 rule');
  await query.press('Enter');
  await expect(dialog.locator('.cm-line').first()).toHaveText('# part 8');
  await dialog.getByRole('button', { name: 'Folders', exact: true }).click();
  const tree = dialog.getByRole('tree', { name: 'Project rules' });
  await expect(tree.getByRole('treeitem', { name: /^apps\/part-8/ })).toHaveAttribute('aria-expanded', 'true');
  await expect(tree.getByRole('treeitem')).toHaveCount(2);
  await query.press('ArrowDown');
  await expect(tree.getByRole('treeitem').first()).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await expect(tree.getByRole('treeitem').last()).toBeFocused();
  await check(page, `path-rules-${ui}`);

  await query.fill('no-such-path');
  await expect(dialog.getByText('Nothing found.', { exact: true })).toBeVisible();
  await fixed.first().click();
  await page.keyboard.press('Escape');
  await expect(query).toHaveValue('');
  await expect(dialog).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);

  // The chosen view also applies to the files of a commit.
  await openView(page, 'History');
  await expect(page.getByRole('tree', { name: 'Files in this commit' })).toBeVisible();
});

test('stopping tracking uses the displayed matches and asks before changing Git', async ({ page, world }) => {
  const repo = world.repo('shop');
  const logs = ['cache/app-1.log', 'cache/app-2.log', 'cache/keep.log', ...Array.from({ length: 6 }, (_, at) => `other/${at}.log`)];
  for (const path of logs) repo.write(path, 'old log\n');
  repo.commit('feat: add logs');
  repo.write('.gitignore', '*.log\n');
  repo.commit('chore: ignore logs');
  await open(page, world, [repo]);
  const dialog = await ignoreRules(page);
  const query = dialog.getByRole('searchbox', { name: 'Find in this list' });
  await query.fill('APP cache');
  const all = dialog.getByRole('button', { name: 'Stop tracking 2 matches', exact: true });
  await expect(all).toBeVisible();
  await dialog.locator('.path-list').filter({ has: page.getByRole('button', { name: 'Stop tracking 2 matches', exact: true }) })
    .getByRole('button', { name: 'Folders', exact: true }).click();
  const tree = dialog.getByRole('tree', { name: 'Files the rules do not reach' });
  await tree.getByRole('button', { name: 'Stop tracking 2 matches · cache' }).click();
  const question = page.getByRole('dialog', { name: 'Stop tracking these files?' });
  for (const path of logs.slice(0, 2)) await expect(question).toContainText(path);
  await expect(question).not.toContainText('keep.log');
  await question.getByRole('button', { name: 'Cancel' }).click();
  expect(repo.git('ls-files', '--', '*.log').split('\n')).toEqual(logs);
  await all.click();
  await question.getByRole('button', { name: 'Stop tracking', exact: true }).click();
  await expect(dialog.getByText('Nothing found.', { exact: true })).toBeVisible();
  expect(repo.git('ls-files', '--', '*.log').split('\n')).toEqual(logs.slice(2));
  expect(repo.read(logs[0]!)).toBe('old log\n');
  await expect(query).toHaveValue('APP cache');
});

test('comparison search clears before Escape closes the window', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('README.md', '# Shop\n');
  repo.commit('feat: start');
  repo.git('branch', 'old');
  for (let at = 0; at < 9; at++) repo.write(`src/part-${at}/readme.md`, `# Part ${at}\n`);
  repo.commit('feat: add parts');
  await open(page, world, [repo]);
  await openView(page, 'Branches and backups');
  await page.getByRole('listitem').filter({ hasText: /^old/ }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Compare with main' }).click();
  const dialog = page.getByRole('dialog');
  const query = dialog.getByRole('searchbox', { name: 'Find in this list' });
  await query.fill('part-8 README');
  await query.press('Enter');
  await expect(dialog.getByRole('list', { name: 'Files in this commit' }).getByTitle('src/part-8/readme.md'))
    .toHaveAttribute('aria-current', 'true');
  await query.press('Escape');
  await expect(query).toHaveValue('');
  await expect(dialog).toBeVisible();
  await query.press('Escape');
  await expect(dialog).toHaveCount(0);
});

test('first commit search leaves the total on the commit button', async ({ page, world }) => {
  const repo = world.repo('shop');
  for (let at = 0; at < 10; at++) repo.write(`draft/part-${at}.txt`, 'draft\n');
  await open(page, world, [repo]);
  await openView(page, 'Changes');
  await page.getByRole('button', { name: 'Prepare the first commit', exact: true }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('searchbox', { name: 'Find in this list' }).fill('draft part-9');
  await expect(dialog.getByRole('list', { name: 'Paths' }).getByRole('listitem')).toHaveCount(1);
  await expect(dialog.getByRole('button', { name: 'Commit 10 files' })).toBeVisible();
});

test('the list of unread files in the history can be searched', async ({ page, world }) => {
  const repo = world.repo('shop');
  for (let at = 0; at < 9; at++) repo.write(`conf/part-${at}/data.json`, 'fixture\0');
  repo.commit('test: add binary fixtures');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: /^shop/ }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Secrets in the history' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByText('9 files were not checked', { exact: false }).click();
  await dialog.getByRole('searchbox', { name: 'Find in this list' }).fill('PART-8 data');
  const list = dialog.getByRole('list', { name: 'Unchecked files' });
  await expect(list.getByRole('listitem')).toHaveCount(1);
  await expect(list.getByTitle('conf/part-8/data.json', { exact: true })).toBeVisible();
});

test('one search scopes staging and keeps the keyboard on its file while Git refreshes', async ({ page, world }) => {
  const repo = world.repo('shop');
  const files = ['src/FRONT-api.ts', 'src/front-end.ts', 'src/other.ts', ...Array.from({ length: 7 }, (_, at) => `docs/${at}.md`)];
  for (const path of files) repo.write(path, 'old\n');
  repo.commit('feat: start');
  for (const path of files) repo.write(path, `new ${path}\n`);
  await open(page, world, [repo]);
  await openView(page, 'Changes');
  // The page is there for this list: it takes the room it needs, and does not scroll by itself.
  const height = (box: Element) => [box.scrollHeight, box.clientHeight];
  const [needs, has] = await page.getByRole('list', { name: 'Not staged', exact: true }).evaluate(height);
  expect(has).toBe(needs);
  const query = search(page);
  // With real keys: filled in at once right after a click, it would count as the answer to that click, and rows would glide away.
  await query.pressSequentially('fRoNT SRC');
  const list = page.getByRole('list', { name: 'Not staged', exact: true });
  await expect(list.getByRole('listitem')).toHaveCount(2);
  await query.press('ArrowDown');
  await expect(list.getByRole('button', { name: /FRONT-api/ }).first()).toBeFocused();
  await page.keyboard.press('ArrowDown');
  const second = list.getByRole('button', { name: /front-end\.ts/ }).first();
  await expect(second).toBeFocused();
  expect(await movedMeanwhile(page, list, '/status')).toBe(0);
  await expect(second).toBeFocused();
  await expect(query).toHaveValue('fRoNT SRC');
  repo.write('docs/new.md', 'a new file\n');
  const updated = page.waitForResponse(async (response) =>
    response.url().endsWith('/status') && response.ok() && (await response.text()).includes('docs/new.md'));
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await updated;
  await expect(second).toBeFocused();

  await page.getByRole('button', { name: 'Stage 2 matches', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Unstage 2 matches', exact: true })).toBeVisible();
  expect(repo.git('diff', '--cached', '--name-only').split('\n')).toEqual(files.slice(0, 2));
  await page.getByRole('button', { name: 'Unstage 2 matches', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Stage 2 matches', exact: true })).toBeVisible();
  await query.press('Escape');
  await expect(query).toHaveValue('');
  await expect(page.getByRole('button', { name: 'Stage all', exact: true })).toBeVisible();
  await expect(list.getByRole('listitem')).toHaveCount(11);
});

test('history searches all 6000 files with only 500 rows drawn at first', async ({ page, world, ui }) => {
  test.slow();
  const repo = world.repo('shop');
  repo.write('README.md', '# Shop\n');
  repo.commit('feat: start');
  for (let at = 0; at < 6000; at++) repo.write(`bulk/part-${Math.floor(at / 100)}/entry-${at}.txt`, `${at}\n`);
  repo.commit('feat: many paths');
  await open(page, world, [repo]);
  await openView(page, 'History');
  await page.getByRole('button', { name: /feat: many paths/ }).first().click();
  const list = page.getByRole('list', { name: 'Files in this commit' });
  await expect(list.getByRole('listitem')).toHaveCount(500);
  expect(await list.evaluate((area) => area.scrollHeight > area.clientHeight && area.clientHeight <= 240)).toBe(true);
  await search(page).fill('PART-59 ENTRY-5999');
  await expect(list.getByRole('listitem')).toHaveCount(1);
  await search(page).press('Enter');
  await expect(list.getByRole('button', { name: /entry-5999/ })).toHaveAttribute('aria-current', 'true');
  await page.getByRole('button', { name: 'Folders', exact: true }).click();
  await expect(search(page)).toHaveValue('PART-59 ENTRY-5999');
  const tree = page.getByRole('tree', { name: 'Files in this commit' });
  await expect(tree.getByRole('treeitem')).toHaveCount(2);
  await expect(tree.getByRole('treeitem').first()).toHaveAttribute('aria-expanded', 'true');
  await check(page, `path-history-${ui}`);
});
