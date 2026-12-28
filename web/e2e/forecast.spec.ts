import type { Page } from '@playwright/test';
import { check } from './checks';
import { agree, call, diverged, expect, open, openView, sync, test, type Repo, type World } from './world';

// Whatever Git does because of the user is tried out and shown first.

const dialog = (page: Page) => page.getByRole('dialog').last();
const dots = (page: Page) => dialog(page).locator('.stage-rows li');
/** The pictures play once by themselves. */
async function played(page: Page) {
  await expect(dialog(page).getByRole('button', { name: /^(After|之后|Nachher)$/ })).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('.flip-ghost')).toHaveCount(0);
}

/** `main` with a commit of its own, and a copy that somebody else also uses. */
function shared(world: World): { repo: Repo; other: Repo } {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  const remote = `${world.folder}/shop.git`;
  repo.git('clone', '-q', '--bare', '.', remote);
  repo.git('remote', 'add', 'origin', remote);
  repo.git('fetch', '-q');
  repo.git('branch', '-q', '--set-upstream-to=origin/main');
  const other = world.repo('other');
  other.git('remote', 'add', 'origin', remote);
  other.git('pull', '-q', 'origin', 'main');
  return { repo, other };
}

function publish(other: Repo, file: string, subject: string) {
  other.write(file, 'x\n');
  other.commit(subject);
  other.git('push', '-q', 'origin', 'HEAD:main');
}

test('a pull and a push show what comes and where it goes', async ({ page, world, ui }) => {
  const { repo, other } = shared(world);
  await open(page, world, [repo]);
  const subject = () => repo.git('log', '-1', '--format=%s');
  await sync(page, ui, 'Pull');
  await expect(page.getByText('Up to date with the remote')).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(0);

  publish(other, 'b.txt', 'feat: theirs');
  await sync(page, ui, 'Pull');
  await expect(dialog(page)).toContainText('Pull into main?');
  await expect(dots(page).filter({ hasText: 'feat: theirs' })).toBeVisible();
  await expect(dialog(page)).toContainText('1 file in your folder changes');
  await agree(page, 'Cancel');
  expect(subject()).toBe('feat: start');
  await sync(page, ui, 'Pull');
  await agree(page, 'Pull');
  await expect.poll(subject).toBe('feat: theirs');

  repo.write('c.txt', '1\n');
  repo.commit('feat: mine');
  await sync(page, ui, 'Push');
  await expect(dialog(page)).toContainText('Push main?');
  await expect(dialog(page)).toContainText('Goes to the branch main at');
  await expect(dialog(page)).toContainText(`${world.folder}/shop.git`);
  await played(page);
  await check(page, `forecast-push-${ui}`);
  await page.keyboard.press('Escape');
  const published = () => repo.git('ls-remote', 'origin', 'main').split('\t')[0];
  expect(published()).toBe(repo.git('rev-parse', 'HEAD~1'));
  await sync(page, ui, 'Push');
  await agree(page, 'Push');
  await expect.poll(published).toBe(repo.git('rev-parse', 'HEAD'));
});

test('a second stash keeps the one already put aside', async ({ page, world, ui }) => {
  const { repo } = shared(world);
  repo.write('a.txt', 'first');
  repo.git('stash', 'push', '-m', 'first');
  repo.write('a.txt', 'second');
  await open(page, world, [repo]);
  await openView(page, 'Branches and backups');
  if (ui === 'glass') await page.getByRole('button', { name: 'Put aside', exact: true }).click();
  await page.getByLabel('Note (optional)').fill('second');
  await page.locator('form').getByRole('button', { name: 'Put aside', exact: true }).click();
  await expect(dialog(page)).toContainText('A new stash is added and existing stashes are kept');
  await expect(dialog(page)).not.toContainText('The changes put aside leave the list');
  await agree(page, 'Put aside');
  await expect.poll(() => repo.git('stash', 'list', '--format=%s')).toBe('On main: second\nOn main: first');
});

test('a pull counts unpushed commits after fetching', async ({ page, world, ui }) => {
  const { repo, other } = shared(world);
  repo.write('b.txt', '1\n');
  repo.commit('feat: shared');
  repo.write('c.txt', '2\n');
  repo.commit('feat: local');
  // A second checkout publishes the first commit without updating this one's tracking ref.
  other.git('fetch', '-q', repo.path, 'main');
  other.git('push', '-q', 'origin', 'FETCH_HEAD~1:refs/heads/main');
  expect(repo.git('rev-list', '--count', 'origin/main..HEAD')).toBe('2');
  await open(page, world, [repo]);
  await sync(page, ui, 'Pull');
  await expect(page.getByText('No new remote commits, 1 commit left to push')).toBeVisible();
  await expect(page.getByText('Up to date with the remote')).toHaveCount(0);
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(repo.git('rev-list', '--count', 'origin/main..HEAD')).toBe('1');
});

test('the menu of a project in the list asks, too, and says which project it is', async ({ page, world }) => {
  const { repo, other } = shared(world);
  publish(other, 'b.txt', 'feat: theirs');
  await open(page, world, [repo]);
  const row = page.getByRole('navigation').getByRole('listitem').filter({ hasText: 'shop' });
  const choose = async (name: string) => {
    await row.click({ button: 'right' });
    await page.getByRole('menu').getByRole('menuitem', { name, exact: true }).click();
  };
  await choose('Pull');
  await expect(dialog(page)).toContainText('shop: Pull into main?');
  await agree(page, 'Cancel');
  expect(repo.git('log', '-1', '--format=%s')).toBe('feat: start');
  await choose('Pull');
  await agree(page, 'Pull');
  await expect.poll(() => repo.git('log', '-1', '--format=%s')).toBe('feat: theirs');
  repo.write('c.txt', '1\n');
  repo.commit('feat: mine');
  await choose('Push');
  await expect(dialog(page)).toContainText('shop: Push main?');
  await agree(page, 'Push');
  await expect.poll(() => repo.git('ls-remote', 'origin', 'main')).toContain(repo.git('rev-parse', 'HEAD'));
});

test('replacing the remote branch shows what is lost there and keeps it', async ({ page, world, ui }) => {
  const { repo, other } = shared(world);
  repo.write('c.txt', '1\n');
  repo.commit('feat: mine');
  repo.git('push', '-q', 'origin', 'main');
  repo.git('reset', '-q', '--hard', 'HEAD~1');
  repo.write('d.txt', '1\n');
  repo.commit('feat: mine, done better');
  const published = () => repo.git('ls-remote', 'origin', 'main').split('\t')[0];
  await open(page, world, [repo]);
  await sync(page, ui, 'Push');
  await expect(dialog(page)).toContainText('The remote has commits you do not have');
  await expect(dialog(page)).toContainText('1 commit is no longer on any branch, a backup is kept');
  await played(page);
  await check(page, `forecast-force-${ui}`);
  await agree(page, 'Replace remote branch');
  await expect.poll(published).toBe(repo.git('rev-parse', 'HEAD'));
  expect(repo.git('for-each-ref', '--format=%(subject)', 'refs/owo-backup').split('\n')).toContain('feat: mine');

  // What somebody else pushed is never replaced.
  other.git('pull', '-q', '--no-rebase', '-X', 'theirs', 'origin', 'main', '--allow-unrelated-histories');
  publish(other, 'b.txt', 'feat: theirs');
  const theirs = other.git('rev-parse', 'HEAD');
  repo.git('commit', '-q', '--amend', '-m', 'feat: mine, once more');
  repo.git('fetch', '-q');
  await sync(page, ui, 'Push');
  await expect(page.getByText('The remote has commits you do not have. Pull first.')).toBeVisible();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(published()).toBe(theirs);
});

test('asks once more if the project changed while the question was open', async ({ page, world, ui }) => {
  const repo = diverged(world);
  repo.write('only here.txt', 'x');
  repo.write('nested/also.txt', 'y');
  repo.commit('feat: two files');
  await open(page, world, [repo]);
  await openView(page, 'Branches and backups');
  const main = page.getByRole('list', { name: 'On this computer' }).getByRole('listitem').filter({ hasText: 'main' });
  const change = async () => {
    if (ui === 'glass') await main.getByRole('button').first().click();
    await page.getByRole('button', { name: /^Switch/ }).last().click();
  };
  await change();
  await expect(dialog(page)).toContainText('Switch to main?');
  const removed = dialog(page).getByRole('list', { name: 'Removed only from this folder' });
  await expect(removed).toContainText('only here.txt');
  await expect(removed).toContainText('nested/also.txt');
  repo.write('late.txt', '1\n');
  await agree(page, 'Switch to main');
  await expect(dialog(page)).toContainText('The project just changed. This is how it looks now.');
  expect(repo.git('branch', '--show-current')).toBe('topic');
  await agree(page, 'Switch to main');
  await expect.poll(() => repo.git('branch', '--show-current')).toBe('main');
});

test('a whole version of a file is taken only after a question', async ({ page, world }) => {
  const repo = diverged(world);
  repo.git('rm', '-q', 'greeting.txt');
  repo.commit('feat: no greeting');
  try {
    repo.git('merge', 'main');
  } catch {
    // Conflicts are the point.
  }
  await open(page, world, [repo]);
  await page.getByRole('button', { name: /^Delete the file, as in/ }).click();
  await expect(dialog(page)).toContainText('everything the other side changed is lost');
  await expect(dialog(page).getByRole('button', { name: 'Delete file', exact: true })).toBeVisible();
  await agree(page, 'Cancel');
  expect(repo.git('status', '--porcelain')).toBe('DU greeting.txt');
  await page.getByRole('button', { name: /^Keep the version from/ }).click();
  await agree(page, 'Use this version');
  await expect(page.getByText('greeting.txt is resolved')).toBeVisible();
  await page.getByRole('button', { name: 'Finish the merge' }).click();
  await expect(dialog(page)).toContainText('What you resolved is saved as a commit.');
  await agree(page, 'Finish the merge');
  await expect.poll(() => repo.git('rev-list', '--count', '--merges', 'HEAD')).toBe('1');
});

test('without previews there is still a question', async ({ page, world, ui }) => {
  const repo = diverged(world);
  await open(page, world, [repo]);
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, rehearse: { on: false, without: [] } });
  await page.reload();
  await openView(page, 'Branches and backups');
  await page.getByPlaceholder('For example feat/new-idea').first().fill('feat/x');
  await page.getByRole('button', { name: 'Create', exact: true }).click();
  await expect(dialog(page)).toContainText('Create the branch feat/x?');
  await expect(dialog(page).locator('.stage-frame')).toHaveCount(0);
  await check(page, `forecast-plain-${ui}`);
  await agree(page, 'Create and switch to feat/x');
  await expect.poll(() => repo.git('branch', '--show-current')).toBe('feat/x');
});

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360 },
  { language: 'de', scheme: 'dark', width: 860 },
  { language: 'zh-CN', scheme: 'dark', width: 1360 },
  { language: 'zh-CN', scheme: 'light', width: 390 },
  { language: 'de', scheme: 'light', width: 320 },
] as const;

for (const { language, scheme, width } of LOOKS) {
  test(`a question with a preview looks right: ${language}, ${scheme}, ${width}px`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const repo = world.repo('shop');
    repo.write('a.txt', '1\n');
    repo.commit('feat: start');
    repo.write('a-file-with-quite-a-long-name-for-a-narrow-screen.txt', '1\n');
    repo.write('a.txt', '2\n');
    await open(page, world, [repo]);
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language });
    await page.setViewportSize({ width, height: 860 });
    await page.reload();
    await openView(page, { en: 'Branches and backups', de: 'Branches und Sicherungen', 'zh-CN': '分支与备份' }[language]);
    const put = { en: 'Put aside', de: 'Beiseitelegen', 'zh-CN': '收起' }[language];
    if (ui === 'glass') await page.getByRole('button', { name: put === '收起' ? '临时收起' : /^(Put aside|Beiseitegelegt)$/ }).first().click();
    await page.locator('form').getByRole('button', { name: put, exact: true }).click();
    await played(page);
    await check(page, `forecast-${ui}-${language}-${scheme}-${width}`);
    await agree(page, put);
    await expect.poll(() => repo.git('status', '--porcelain')).toBe('');
  });
}

test('finishing a merge asks about the unstaged resolution and uses the reviewed message', async ({ page, world }) => {
  const repo = diverged(world);
  expect(() => repo.git('merge', 'main')).toThrow();
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'A, then B' }).click();
  await page.getByRole('button', { name: 'Save and mark as resolved' }).click();
  const message = page.getByLabel('Merge commit message');
  await expect(message).toHaveValue(/^Merge /);
  await message.fill('merge: keep both greetings');
  await page.getByRole('button', { name: 'Unstage greeting.txt' }).click();
  await expect(page.getByRole('button', { name: 'Stage greeting.txt', exact: true })).toBeVisible();
  const finish = page.getByRole('button', { name: 'Finish the merge' });
  await finish.click();
  await expect(dialog(page)).toContainText('greeting.txt');
  await expect(dialog(page).getByRole('radio', { name: 'Go back and review' })).toBeChecked();
  await page.keyboard.press('Enter');
  await expect(dialog(page)).toHaveCount(0);
  expect(repo.git('rev-list', '--count', '--merges', 'HEAD')).toBe('0');
  await finish.click();
  await dialog(page).getByRole('radio', { name: /Finish with staged changes only/ }).check();
  await agree(page, 'Next');
  await expect(dialog(page).getByRole('button', { name: 'Finish with staged changes only' })).toBeVisible();
  await expect(dialog(page)).toContainText('leaves out the unstaged edits');
  await expect(dialog(page)).toContainText('greeting.txt');
  await agree(page, 'Cancel');
  await finish.click();
  await dialog(page).getByRole('radio', { name: 'Stage these results and finish' }).check();
  await agree(page, 'Next');
  await expect(dialog(page)).toContainText('merge: keep both greetings');
  await agree(page, 'Stage these results and finish');
  await expect(page.getByText('Finished', { exact: true })).toBeVisible();
  expect(repo.git('log', '-1', '--format=%s')).toBe('merge: keep both greetings');
  expect(repo.git('show', 'HEAD:greeting.txt')).toContain('hello from main');
  repo.write('new.txt', 'new');
  await page.reload();
  await expect(page.getByLabel('Commit message')).toHaveValue('');
});

test('copying a conflicting commit says what needs resolving before starting', async ({ page, world }) => {
  const repo = diverged(world);
  await open(page, world, [repo]);
  await openView(page, 'History');
  await page.getByRole('list', { name: 'History' }).getByRole('listitem')
    .filter({ hasText: 'feat: greet from main' }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: /cherry-pick/ }).click();
  await expect(dialog(page)).toContainText('Resolve the conflict in 1 file before committing.');
  await expect(dialog(page).getByRole('button', { name: 'Start copying and resolve conflicts' })).toBeVisible();
  await agree(page, 'Cancel');
  expect(repo.git('status', '--porcelain')).toBe('');
});

test('a different branch is opened before restoring the selected backup', async ({ page, world, ui }) => {
  const repo = diverged(world);
  const old = repo.git('rev-parse', 'main~1');
  const current = repo.git('rev-parse', 'main');
  repo.git('update-ref', 'refs/owo-backup/1798000000000/reset/main', old);
  repo.git('update-ref', 'refs/owo-backup/1798000000001/reset/topic', current);
  await open(page, world, [repo]);
  await openView(page, 'Branches and backups');
  if (ui === 'glass') {
    await page.getByRole('button', { name: 'Backups', exact: true }).click();
    await page.getByRole('list', { name: 'Backups' }).getByRole('button', { name: /Before moving back main/ }).click();
  }
  await page.getByRole('button', { name: 'Switch to main first' }).click();
  await agree(page, 'Switch to main');
  await expect.poll(() => repo.git('branch', '--show-current')).toBe('main');
  expect(repo.git('rev-parse', 'HEAD')).toBe(current);
  const opened = ui === 'glass' ? page.getByRole('region', { name: 'Backups' }) : page.locator('.backup-details[open]');
  await expect(opened).toContainText(old);
  const area = ui === 'glass' ? page : page.locator('.branches > li').filter({ has: opened });
  await area.getByRole('button', { name: 'Restore', exact: true }).click();
  await expect(dialog(page)).toContainText(old.slice(0, 8));
  await agree(page, 'Restore');
  await expect.poll(() => repo.git('rev-parse', 'HEAD')).toBe(old);
});
