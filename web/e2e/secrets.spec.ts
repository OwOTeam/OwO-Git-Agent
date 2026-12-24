import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { call, expect, open, test, type World } from './world';

/** Put together here, so that no other scanner stops at this file. */
const TOKEN = `ghp_${'q7Rt2mZx9KpLw4VbN8sYc3HdF6gJ5TkP1aQe'}`;
const PASSWORD = ['hunter2', 'kept', 'private'].join('-');

function shop(world: World) {
  const repo = world.repo('shop');
  repo.write('main.py', 'print(1)\n');
  repo.commit('feat: start');
  repo.write('config.yaml', `name: shop\ndatabase:\n  password: ${PASSWORD}\n`);
  repo.write('main.py', `print(1)\nKEY = '${TOKEN}'\n`);
  repo.write('.env', 'MODE=1\n');
  repo.git('add', '--all');
  return repo;
}

const dialog = (page: Page) => page.getByRole('dialog').last();
const part = (page: Page, name: string) =>
  dialog(page).locator('.secrets__file').filter({ has: page.getByRole('heading', { name, exact: true }) });
const files = (repo: { git: (...words: string[]) => string }) => repo.git('ls-tree', '--name-only', 'HEAD').split('\n');

async function commit(page: Page, count: string) {
  await page.getByLabel('Commit message').fill('feat: settings');
  await page.getByRole('button', { name: `Commit ${count}` }).click();
  await expect(dialog(page)).toContainText('There may be secrets in this commit');
}

test('stops a commit with secrets, and lets the user decide about each', async ({ page, world, ui }) => {
  const repo = shop(world);
  const before = repo.git('rev-parse', 'HEAD');
  await open(page, world, [repo]);
  await commit(page, '3 files');
  await expect(part(page, 'main.py')).toContainText(/Secret.*GitHub key.*Line 2.*ghp_…/);
  await expect(part(page, 'config.yaml')).toContainText(/Check this.*Password or key written out.*Line 3/);
  await expect(part(page, '.env')).toContainText('Files like this usually stay on your computer');
  await check(page, `secrets-commit-${ui}`);
  // Where they are is enough. The page never gets them.
  await expect(dialog(page)).not.toContainText(PASSWORD);
  await expect(dialog(page)).not.toContainText(TOKEN);
  const go = dialog(page).getByRole('button', { name: 'Commit', exact: true });
  await expect(go).toBeDisabled();

  await part(page, '.env').getByRole('button', { name: 'Leave out of this commit' }).click();
  await expect(part(page, '.env')).toHaveCount(0);
  await part(page, 'config.yaml').getByRole('button', { name: 'Not a secret' }).click();
  await expect(part(page, 'config.yaml')).toHaveCount(0);
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(part(page, 'config.yaml')).toBeVisible();
  await part(page, 'config.yaml').getByRole('button', { name: 'Leave out of this commit' }).click();
  await expect(part(page, 'config.yaml')).toHaveCount(0);
  await expect(go).toBeDisabled();
  expect(repo.git('rev-parse', 'HEAD')).toBe(before);

  await dialog(page).getByRole('checkbox', { name: /want to commit anyway/ }).check();
  await go.click();
  await expect(page.getByText('Committed', { exact: true })).toBeVisible();
  expect(files(repo)).toEqual(['main.py']);
  expect(repo.read('config.yaml')).toContain(PASSWORD);
});

test('takes a file out of the commit and ignores it from then on', async ({ page, world }) => {
  const repo = shop(world);
  repo.git('restore', '--staged', '--worktree', 'main.py');
  repo.git('rm', '-q', '--cached', 'config.yaml');
  await open(page, world, [repo]);
  await commit(page, '1 file');
  await part(page, '.env').getByRole('button', { name: 'Leave out and ignore…' }).click();
  await expect(dialog(page)).toContainText('Ignore .env');
  await dialog(page).getByRole('button', { name: 'Ignore', exact: true }).click();
  await expect.poll(() => existsSync(join(repo.path, '.gitignore')) && repo.read('.gitignore')).toContain('/.env');
  expect(repo.git('diff', '--cached', '--name-only')).toBe('');
  expect(repo.read('.env')).toBe('MODE=1\n');
  // The message is still there for the next try.
  await expect(page.getByLabel('Commit message')).toHaveValue('feat: settings');
});

test('what is not a secret does not come up again', async ({ page, world }) => {
  const repo = shop(world);
  repo.git('rm', '-q', '--cached', '.env');
  repo.git('restore', '--staged', '--worktree', 'main.py');
  await open(page, world, [repo]);
  await commit(page, '1 file');
  await part(page, 'config.yaml').getByRole('button', { name: 'Not a secret' }).click();
  await expect(dialog(page)).toContainText('Nothing else was found');
  await expect(dialog(page)).not.toContainText('There may be secrets');
  await check(page, 'secrets-clean');
  await dialog(page).getByRole('button', { name: 'Commit', exact: true }).click();
  await expect(page.getByText('Committed', { exact: true })).toBeVisible();
  repo.write('config.yaml', `name: other\ndatabase:\n  password: ${PASSWORD}\n  port: 1\n`);
  repo.git('add', '--all', 'config.yaml');
  await page.getByLabel('Commit message').fill('feat: port');
  await page.getByRole('button', { name: 'Commit 1 file' }).click();
  await expect.poll(() => repo.git('log', '-1', '--format=%s')).toBe('feat: port');
});

test('looks once more before a push, also at commits from elsewhere', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  repo.git('init', '-q', '--bare', '../shop.git');
  repo.git('remote', 'add', 'origin', '../shop.git');
  repo.git('push', '-q', '-u', 'origin', 'main');
  const published = repo.git('rev-parse', 'origin/main');
  repo.write('main.py', `KEY = '${TOKEN}'\n`);
  repo.commit('feat: key');
  // Taken out again, but the history still has it.
  repo.write('main.py', '\n');
  repo.commit('fix: no key');
  await open(page, world, [repo]);
  const push = page.getByRole('button', { name: /^Push/ }).first();
  await push.click();
  await expect(dialog(page)).toContainText('There may be secrets in this push');
  await expect(part(page, 'main.py')).toContainText(/GitHub key.*Line 1/);
  await expect(dialog(page).getByRole('button', { name: 'Leave out of this commit' })).toHaveCount(0);
  await check(page, `secrets-push-${ui}`);
  await dialog(page).getByRole('button', { name: 'Tidy up unpushed commits…' }).click();
  await expect(dialog(page)).toContainText('fix: no key');
  await page.keyboard.press('Escape');
  expect(repo.git('ls-remote', 'origin', 'main')).toContain(published);

  await push.click();
  await dialog(page).getByRole('checkbox', { name: /want to push anyway/ }).check();
  await dialog(page).getByRole('button', { name: 'Push', exact: true }).click();
  await expect(page.getByRole('dialog', { name: 'Push main?' })).toContainText('../shop.git');
  await dialog(page).getByRole('button', { name: 'Push', exact: true }).click();
  await expect.poll(() => repo.git('ls-remote', 'origin', 'main')).toContain(repo.git('rev-parse', 'HEAD'));
});

test('commits from a terminal are checked if the user wants it', async ({ page, world, ui }) => {
  const repo = shop(world);
  const hook = join(repo.path, '.git/hooks/pre-commit');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: /^shop/ }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Project settings' }).click();
  const box = page.getByRole('checkbox', { name: 'Also look for secrets when committing in a terminal' });
  await expect(box).not.toBeChecked();
  await box.click();
  await expect(dialog(page)).toContainText(hook);
  expect(existsSync(hook)).toBe(false);
  await dialog(page).getByRole('button', { name: 'Turn on' }).click();
  await expect(box).toBeChecked();
  await check(page, `secrets-hook-${ui}`);

  // With the real program, as a terminal or an agent would do it.
  const env = { ...process.env, ...world.env, OWO_GIT_AGENT_HOME: join(repo.path, '../home') };
  const commit = () => spawnSync('git', ['-c', 'commit.gpgsign=false', 'commit', '-m', 'x'], { cwd: repo.path, env, encoding: 'utf8' });
  const stopped = commit();
  expect(stopped.status).not.toBe(0);
  expect(stopped.stderr).toContain('config.yaml:3  password or key');
  expect(stopped.stderr).toContain('main.py:2  key for GitHub  ghp_…');
  expect(stopped.stderr).not.toContain(PASSWORD);
  expect(stopped.stderr).not.toContain(TOKEN);

  await box.click();
  await dialog(page).getByRole('button', { name: 'Turn off' }).click();
  await expect(box).not.toBeChecked();
  expect(existsSync(hook)).toBe(false);
  expect(commit().status).toBe(0);
});

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360 },
  { language: 'de', scheme: 'dark', width: 860 },
  { language: 'zh-CN', scheme: 'dark', width: 1360 },
  { language: 'zh-CN', scheme: 'light', width: 390 },
  { language: 'de', scheme: 'light', width: 320 },
] as const;

for (const { language, scheme, width } of LOOKS) {
  test(`findings look right: ${language}, ${scheme}, ${width}px`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const repo = shop(world);
    repo.write('deploy/a-very-long-folder-name/with-another-long-one/settings-of-the-server.yaml', `password: ${PASSWORD}\ntoken: ${PASSWORD}\n`);
    repo.write('windows.config', '\ufeff\0');
    repo.git('add', '--all');
    await open(page, world, [repo]);
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language });
    await page.setViewportSize({ width, height: 860 });
    await page.reload();
    await page.locator('textarea').first().fill('feat: settings');
    await page.locator('button').filter({ hasText: /^(Commit 5 files|5 Dateien committen|提交 5 个文件)$/ }).click();
    await expect(dialog(page).locator('.secrets__file')).toHaveCount(5);
    await check(page, `${ui}-secrets-${language}-${scheme}-${width}`);
    await dialog(page).locator('.secrets__file li button').last().click();
    await expect(page.locator('dialog[open] .on-top button').first()).toBeVisible();
    await check(page, `${ui}-secrets-${language}-${scheme}-${width}-marked`);
  });
}
