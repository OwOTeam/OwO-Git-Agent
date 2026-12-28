import type { Locator, Page } from '@playwright/test';
import { check } from './checks';
import { agree, call, expect, open, test, type Repo, type World } from './world';

const tab = (page: Page, name: string | RegExp) => page.getByRole('tab', { name }).click();
const dialog = (page: Page) => page.getByRole('dialog');

/** Opens the menu of a row and chooses from it. */
async function choose(page: Page, row: Locator, name: string | RegExp) {
  await row.click({ button: 'right' });
  await page.getByRole('menu').getByRole('menuitem', { name }).click();
}

const commit = (page: Page, subject: string) =>
  page.getByRole('list', { name: 'History' }).getByRole('listitem').filter({ hasText: subject });

/** Three commits on `main`, one of them pushed, and a copy to push to. */
function shared(world: World, name = 'shop') {
  const repo = world.repo(name);
  repo.write('a.txt', 'one\n');
  repo.commit('feat: one');
  const remote = `${world.folder}/${name}.git`;
  repo.git('clone', '-q', '--bare', '.', remote);
  repo.git('remote', 'add', 'origin', remote);
  repo.git('fetch', '-q');
  repo.git('branch', '-q', '--set-upstream-to=origin/main');
  for (const part of ['two', 'three']) {
    repo.write(`${part}.txt`, `${part}\n`);
    repo.commit(`feat: ${part}`);
  }
  return repo;
}

const subjects = (repo: Repo) => repo.git('log', '--format=%s').split('\n');

test('nothing happens in the changes without a second yes', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.commit('init');
  repo.write('a.txt', '2\n');
  await open(page, world, [repo]);
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, confirm_changes: true });
  await page.reload();

  const staged = () => repo.git('diff', '--staged', '--name-only');
  await page.getByRole('button', { name: 'Stage all' }).click();
  await expect(dialog(page)).toContainText('Stage 1 file?');
  await expect(dialog(page)).toContainText('a.txt');
  await agree(page, 'Cancel');
  expect(staged()).toBe('');
  await page.getByRole('button', { name: 'Stage this part' }).click();
  await agree(page, 'Stage');
  await expect.poll(staged).toBe('a.txt');

  await page.getByLabel('Commit message').fill('fix: two');
  await page.getByRole('button', { name: 'Commit 1 file' }).click();
  await expect(dialog(page)).toContainText('Commit to main?');
  await agree(page, 'Cancel');
  await expect(page.getByLabel('Commit message')).toHaveValue('fix: two');
  expect(subjects(repo)).toEqual(['init']);
  await page.getByRole('button', { name: 'Commit 1 file' }).click();
  await agree(page, 'Commit');
  await expect.poll(() => subjects(repo)[0]).toBe('fix: two');

  // Whoever finds this too much can switch it off.
  await page.keyboard.press('Control+,');
  await page.getByLabel('Ask before every action under “Changes”').uncheck();
  await expect.poll(async () => (await call(page, 'GET', '/settings')).confirm_changes).toBe(false);
});

test('a commit shows every branch and tag, and its facts one by one', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.git('add', '--all');
  repo.git('commit', '-q', '-m', 'feat: start\n\nThe reason for it.\n\nCo-authored-by: Bob <bob@example.com>');
  const long = 'feature/a-name-that-is-much-longer-than-any-column-of-the-window-could-ever-be-for-one-line';
  for (const name of [long, 'fix/one', 'fix/two']) repo.git('branch', name);
  repo.git('tag', 'v1.0.0');
  await open(page, world, [repo]);
  await tab(page, 'History');
  const row = commit(page, 'feat: start');
  await expect(row).toContainText('+2');
  const detail = page.locator('.commit-head').locator('..');
  for (const name of ['main', long, 'fix/one', 'fix/two', 'v1.0.0']) {
    await expect(detail.locator('.labels').getByText(name, { exact: true })).toBeVisible();
  }
  await expect(detail.locator('.commit-text')).toHaveText('The reason for it.');
  const fact = (name: string) =>
    detail.locator('.facts > div').filter({ has: page.locator('dt').getByText(name, { exact: true }) });
  await expect(fact('Co-authored-by')).toContainText('Bob');
  await expect(fact('Author')).toContainText('ann@example.com');
  await expect(fact('Commit')).toContainText(repo.git('rev-parse', 'HEAD'));

  // A long name wraps and is never cut, wherever it stands.
  repo.git('switch', '-q', long);
  await page.reload();
  // The list of projects is there first, the history a moment later.
  await expect(page.getByText(long, { exact: true }).nth(1)).toBeVisible();
  const whole = await page.evaluate((name) => {
    const found = [...document.querySelectorAll('*')].filter(
      (item) => item.children.length === 0 && item.textContent === name,
    );
    const cut = (item: Element): boolean => {
      const box = item.getBoundingClientRect();
      for (let at = item.parentElement; at; at = at.parentElement) {
        const around = at.getBoundingClientRect();
        const style = getComputedStyle(at);
        if (style.overflowX !== 'visible' && box.right > around.right + 1) return true;
      }
      return item.scrollWidth > item.clientWidth + 1 && getComputedStyle(item).overflowX !== 'visible';
    };
    return { count: found.length, cut: found.filter(cut).map((item) => item.outerHTML) };
  }, long);
  expect(whole.count).toBeGreaterThan(1);
  // The glass interface keeps names on one line, see `names.spec.ts`.
  if (test.info().project.name !== 'glass') expect(whole.cut).toEqual([]);
  await check(page, `${test.info().project.name}-long-branch`);
});

test('commits have a menu: branch, copy, undo, move back', async ({ page, world }) => {
  const repo = shared(world);
  repo.git('switch', '-q', '-c', 'topic', 'HEAD~2');
  repo.write('topic.txt', '1\n');
  repo.commit('feat: topic');
  repo.git('switch', '-q', 'main');
  await open(page, world, [repo]);
  await tab(page, 'History');

  await commit(page, 'feat: two').click({ button: 'right' });
  const menu = page.getByRole('menu', { name: 'feat: two' });
  await expect(menu).toBeVisible();
  await check(page, `${test.info().project.name}-commit-menu`);
  await page.keyboard.press('Escape');
  await expect(menu).toBeHidden();

  await choose(page, commit(page, 'feat: two'), 'New branch here');
  await dialog(page).getByLabel('Name').fill('from-two');
  await agree(page, 'Next');
  await agree(page, 'Create and switch to from-two');
  await expect(commit(page, 'feat: two')).toContainText('from-two');
  await expect.poll(() => repo.git('branch', '--show-current')).toBe('from-two');
  repo.git('switch', '-q', 'main');
  await page.reload();
  await tab(page, 'History');

  await choose(page, commit(page, 'feat: topic'), /cherry-pick/);
  await agree(page, 'Copy to the current branch (cherry-pick)');
  await expect.poll(() => subjects(repo)[0]).toBe('feat: topic');

  await choose(page, commit(page, 'feat: three'), /revert/);
  await agree(page, 'Undo with a new commit (revert)');
  await expect.poll(() => subjects(repo)[0]).toBe('Revert "feat: three"');

  await choose(page, commit(page, 'feat: one'), /reset/);
  await dialog(page).getByText('Keep the changes, not staged').click();
  await agree(page, 'Next');
  await expect(dialog(page)).toContainText('3 commits are no longer on any branch, a backup is kept');
  await agree(page, 'Move back');
  await expect.poll(() => subjects(repo)).toEqual(['feat: one']);
  expect(repo.read('two.txt')).toBe('two\n');

  // Every step is written down, and leads back.
  await tab(page, 'Branches and backups');
  if (test.info().project.name === 'glass') await page.getByRole('button', { name: 'Backups', exact: true }).click();
  await page.getByRole('button', { name: 'What was done here' }).click();
  const steps = dialog(page).getByRole('listitem');
  await expect(steps.first()).toContainText('Moved back');
  await steps.nth(1).getByRole('button', { name: 'Back to this' }).click();
  await agree(page, 'Next');
  await agree(page, 'Move back');
  await expect.poll(() => subjects(repo).length).toBe(5);
});

test('tidies up commits before the first push', async ({ page, world }) => {
  const repo = shared(world);
  repo.write('four.txt', '4\n');
  repo.commit('oops');
  await open(page, world, [repo]);
  await tab(page, 'History');
  await page.getByRole('button', { name: 'Tidy up commits that were not pushed' }).click();
  const rows = dialog(page).getByRole('listitem');
  // The commit that was pushed is not offered.
  await expect(rows).toHaveCount(3);
  await expect(rows.last().locator('option[value="join"]')).toBeDisabled();
  await dialog(page).getByLabel('What happens with “oops”').selectOption({ label: 'Join with the one below' });
  await dialog(page).getByRole('button', { name: 'Move “feat: two” up' }).click();
  await expect(rows.nth(1)).toContainText('feat: two');
  await expect(rows.nth(1).locator('option[value="join"]')).toBeEnabled();
  await expect(rows.last().locator('option[value="join"]')).toBeDisabled();
  await check(page, `${test.info().project.name}-tidy`);
  await dialog(page).getByRole('button', { name: 'Change the message of “feat: two”' }).click();
  await dialog(page).last().getByLabel('Commit message').fill('feat: two and four');
  await agree(page, 'Save commit message');
  await dialog(page).getByRole('button', { name: 'Tidy up commits' }).click();
  await expect(dialog(page)).toHaveCount(2);
  await agree(page, 'Tidy up commits');
  await expect.poll(() => subjects(repo)).toEqual(['feat: two and four', 'feat: three', 'feat: one']);
  expect(repo.git('show', '--name-only', '--format=', 'HEAD').split('\n')).toEqual(['four.txt', 'two.txt']);
});

test('remotes and their branches can be managed', async ({ page, world, ui }) => {
  const repo = shared(world);
  repo.git('push', '-q', 'origin', 'main:old-work');
  await open(page, world, [repo]);
  await tab(page, 'Branches and backups');
  await page.getByRole('button', { name: 'Manage remotes' }).click();
  await expect(dialog(page)).toContainText(`${world.folder}/shop.git`);
  await dialog(page).getByRole('button', { name: 'Add a remote' }).click();
  await dialog(page).last().getByLabel('Name').fill('backup');
  await agree(page, 'Next');
  await dialog(page).last().getByLabel('Address').fill('https://me:secret@example.com/shop.git');
  await agree(page, 'Add a remote');
  await expect(dialog(page)).toContainText('example.com/shop.git');
  await expect(dialog(page)).not.toContainText('secret');
  expect(repo.git('remote', 'get-url', 'backup')).toContain('secret');
  await check(page, `${ui}-remotes`);
  await dialog(page).getByRole('button', { name: 'Remove' }).last().click();
  await agree(page, 'Remove');
  await expect.poll(() => repo.git('remote')).toBe('origin');
  await dialog(page).getByRole('button', { name: 'Close' }).click();

  const branch = page.getByRole('listitem').filter({ hasText: 'origin/old-work' });
  await choose(page, branch, 'Delete on the server');
  await expect(dialog(page)).toContainText('for everybody');
  await agree(page, 'Delete on the server');
  await expect(branch).toBeHidden();
  expect(repo.git('ls-remote', '--heads', 'origin')).not.toContain('old-work');
});

test('offers only what makes sense: no merge on the same commit, no stash without changes', async ({
  page,
  world,
  ui,
}) => {
  const repo = world.repo('code');
  repo.write('a.txt', '1\n');
  repo.commit('init');
  repo.git('branch', 'twin');
  await open(page, world, [repo]);
  await tab(page, 'Branches and backups');
  const twin = page.getByRole('listitem').filter({ hasText: 'twin' });
  if (ui === 'glass') await twin.getByRole('button').click();
  await expect(page.getByText('On the same commit as the current branch')).toBeVisible();
  await expect(page.getByRole('button', { name: /^(Bring in|Merge|Rebase)/ })).toHaveCount(0);
  await twin.click({ button: 'right' });
  await expect(page.getByRole('menuitem', { name: 'Compare with main' })).toBeDisabled();
  await expect(page.getByRole('menuitem', { name: /Merge or rebase/ })).toHaveCount(0);
  await page.keyboard.press('Escape');

  if (ui === 'glass') await page.getByRole('button', { name: 'Put aside', exact: true }).first().click();
  const put = page.locator('form').getByRole('button', { name: 'Put aside', exact: true });
  await expect(put).toBeDisabled();
  await expect(page.getByText('There are no changes to put aside.')).toBeVisible();
  repo.write('b.txt', '1\n');
  await expect(put).toBeEnabled();
  await put.click();
  await agree(page, 'Put aside');
  await expect(put).toBeDisabled();
  // What was put aside before can still come back.
  await page.getByRole('button', { name: 'Bring back' }).click();
  await agree(page, 'Bring back');
  await expect.poll(() => repo.git('status', '--porcelain')).toBe('?? b.txt');
});

test('projects and groups have a menu, and say in words what waits', async ({ page, world }) => {
  const repo = shared(world);
  repo.write('a.txt', 'changed\n');
  repo.write('new.txt', '1\n');
  repo.write('ready.txt', '1\n');
  repo.git('add', 'ready.txt');
  await open(page, world, [repo]);
  const list = page.getByRole('navigation');
  const row = list.getByRole('listitem').filter({ hasText: 'shop' });
  await expect(row).toContainText('1 staged');
  await expect(row).toContainText('1 changed');
  await expect(row).toContainText('1 new');
  await expect(row).toContainText('2 to push');
  await expect(page).toHaveTitle(/^shop - OwO! Git Agent \(Community\) by OwOTeam v[\d.]+ \(build \d{12}\)$/);

  await choose(page, row, 'Move to a group');
  await dialog(page).getByLabel('Group').fill('Customers');
  await agree(page, 'Move to a group');
  const group = list.getByRole('heading', { name: 'Customers' });
  await expect(group).toBeVisible();
  await choose(page, group, 'Rename the group');
  await dialog(page).getByLabel('Group').fill('Clients');
  await agree(page, 'Rename');
  await expect(list.getByRole('heading', { name: 'Clients' })).toBeVisible();
  await choose(page, list.getByRole('heading', { name: 'Clients' }), 'Close this group');
  await expect(row).toBeHidden();

  // Elsewhere there is no menu of the browser either, except in fields.
  await page.mouse.click(700, 500, { button: 'right' });
  await expect(page.getByRole('menuitem', { name: 'Reload the window' })).toBeVisible();
  await page.keyboard.press('Escape');

  // In a window, its items react, too. Escape only closes the menu.
  await choose(page, list.getByRole('heading', { name: 'Clients' }), 'Rename the group');
  const title = dialog(page).getByRole('heading').first();
  await title.click({ button: 'right' });
  await expect(page.getByRole('menu')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('menu')).toHaveCount(0);
  await expect(dialog(page)).toBeVisible();
  await choose(page, title, 'Reload the window');
  await expect(dialog(page)).toHaveCount(0);
});

test('shows the history of a file and who wrote its lines', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('a.txt', 'first\n');
  repo.commit('feat: first line');
  repo.write('a.txt', 'first\nsecond\n');
  repo.commit('feat: second line');
  repo.write('a.txt', 'first\nsecond\nthird\n');
  await open(page, world, [repo]);
  const file = page.getByRole('list', { name: 'Not staged' }).getByRole('listitem');
  await choose(page, file, /blame/);
  const lines = dialog(page).getByRole('region', { name: /^Who wrote each line/ });
  await expect(lines.getByRole('row').filter({ hasText: 'second' }).first()).toContainText('feat: second line');
  await expect(lines).toContainText('Not committed yet');
  await check(page, `${test.info().project.name}-blame`);
  await dialog(page).getByRole('button', { name: 'History of this file' }).click();
  await expect(dialog(page).getByRole('list', { name: 'History of this file' }).getByRole('listitem')).toHaveCount(2);
  await expect(dialog(page)).toContainText('second');
});

test('the lines of a long file stand beside their numbers and their commit', async ({ page, world, ui }) => {
  const repo = world.repo('code');
  const line = (at: number) => `const value${at} = '${at % 9 ? 'short' : 'a long text '.repeat(30)}';`;
  repo.write('a.ts', Array.from({ length: 120 }, (_, at) => line(at + 1)).join('\n'));
  repo.commit('feat: add every value of the shop with a subject that is much longer than its column');
  repo.write('a.ts', Array.from({ length: 120 }, (_, at) => (at === 39 ? "const other = 'x';" : line(at + 1))).join('\n'));
  await open(page, world, [repo]);
  await choose(page, page.getByRole('list', { name: 'Not staged' }).getByRole('listitem'), /blame/);
  const lines = dialog(page).getByRole('region', { name: /^Who wrote each line/ });
  const first = lines.getByRole('row').first();
  await expect(first).toContainText('feat: add every value');
  await check(page, `${ui}-blame-long`);
  const [area, commit, code] = await Promise.all([lines, first.getByRole('rowheader'), first.locator('pre')].map((part) => part.boundingBox()));
  // The commit has room for some words, and the code begins right after it, where everybody sees it.
  expect(commit!.width).toBeGreaterThan(200);
  expect(code!.x - commit!.x - commit!.width).toBeLessThan(80);
  expect(code!.x).toBeLessThan(area!.x + area!.width / 2);
  // Every number stands in the line that it counts.
  const tops = (selector: string) => lines.locator(selector).evaluateAll((all) => all.map((part) => Math.round(part.getBoundingClientRect().top)));
  const [numbers, texts] = [await tops('.origins-table__numbers > span'), await tops('.origins-table__numbers + td pre')];
  expect(new Set(numbers).size).toBe(120);
  expect(texts.map((top, at) => Math.abs(top - numbers[[0, 39, 40][at]!]!) <= 2)).toEqual([true, true, true]);
});

test('compares two branches', async ({ page, world }) => {
  const repo = shared(world);
  repo.git('switch', '-q', '-c', 'topic', 'HEAD~2');
  repo.write('topic.txt', 'hello\n');
  repo.commit('feat: topic');
  await open(page, world, [repo]);
  await tab(page, 'Branches and backups');
  await choose(page, page.getByRole('listitem').filter({ hasText: /^main/ }), 'Compare with topic');
  await expect(dialog(page)).toContainText('Only in main: 2 · only in topic: 1');
  await expect(dialog(page).getByText('feat: three')).toBeVisible();
  await expect(dialog(page).getByText('three.txt').first()).toBeVisible();
});

test('comparing with a newer branch lists what is only there', async ({ page, world }) => {
  const repo = shared(world);
  repo.git('branch', 'topic', 'HEAD~2');
  await open(page, world, [repo]);
  await tab(page, 'Branches and backups');
  await choose(page, page.getByRole('listitem').filter({ hasText: /^topic/ }), 'Compare with main');
  await expect(dialog(page)).toContainText('Only in topic: 0 · only in main: 2');
  await expect(dialog(page).getByText('feat: three')).toBeVisible();
  await expect(dialog(page).getByText('three.txt').first()).toBeVisible();
});

test('the current branch stands out among the others of its commit', async ({ page, world, ui }) => {
  const repo = world.repo('code');
  repo.write('a.txt', 'one\n');
  repo.commit('feat: start');
  for (const name of ['develop', 'feature/login', 'release/2.0']) repo.git('branch', name);
  repo.git('tag', 'v1.0');
  await open(page, world, [repo]);
  await tab(page, 'History');
  const labels = commit(page, 'feat: start').locator('.labels > *');
  await expect(labels.first()).toHaveText('maincurrent');
  await expect(page.locator('.labels__here:visible')).not.toHaveCount(0);
  for (const scheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme: scheme });
    await check(page, `${ui}-current-branch-${scheme}`);
  }
  // Another branch at the same commit: only the mark moves.
  repo.git('switch', '-q', 'develop');
  await page.reload();
  await tab(page, 'History');
  await expect(labels.first()).toHaveText('developcurrent');
  await expect(labels.filter({ hasText: 'release/2.0' })).toHaveText('release/2.0');
});
