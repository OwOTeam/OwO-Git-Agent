import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { onPhone } from './phones';
import { call, expect, open, openView, test as base, type World } from './world';

const test = base.extend({
  world: async ({ world }, use) => {
    world.env.OWO_GIT_AGENT_CODEX = join(import.meta.dirname, '../../crates/engine/tests/agents/codex');
    await use(world);
  },
});

/** A task that made a file in a folder of its own and has ended its turn. */
async function ready(page: Page, world: World, rules = '') {
  const repo = world.repo('shop');
  repo.write('greeting.txt', 'hi\n');
  if (rules) repo.write('.gitignore', rules);
  repo.commit('feat: start');
  await open(page, world, [repo]);
  const { projects } = await call(page, 'GET', '/projects');
  await call(page, 'PUT', `/projects/${projects[0].id}`, { ...projects[0], agent_policy: 'allow' });
  const settings = { agent: 'codex', permission: 'auto', tree: true, push: false, model: null, check: null };
  const task = await call(page, 'POST', `/projects/${projects[0].id}/tasks`, { ...settings, text: 'make something' });
  await page.reload();
  await openView(page, 'Tasks');
  await expect(page.getByText('Ready to review').first()).toBeVisible();
  // The changes are read once. What comes later is not among them.
  await expect(page.getByText('1 changed file')).toBeVisible();
  return { repo, folder: task.tree.folder as string, branch: task.tree.branch as string };
}

/** Another repository. Without a commit, Git cannot even add its folder. */
function other(folder: string, name: string, committed: boolean) {
  const place = join(folder, name);
  mkdirSync(place, { recursive: true });
  const git = (...args: string[]) => execFileSync('git', ['-c', 'user.name=Agent', '-c', 'user.email=a@example.com', '-c', 'commit.gpgsign=false', ...args], { cwd: place });
  git('init', '-q');
  writeFileSync(join(place, 'work.txt'), 'hours of work\n');
  if (!committed) return;
  git('add', 'work.txt');
  git('commit', '-q', '-m', 'work');
}

test('a result is not accepted while another repository would be lost with its folder', async ({ page, world, ui }) => {
  const { repo, folder, branch } = await ready(page, world);
  const start = repo.git('rev-parse', branch);
  other(folder, 'tools/helper', true);
  other(folder, 'a new one', false);
  const accept = page.getByRole('button', { name: 'Accept result', exact: true });
  await accept.click();
  const dialog = page.getByRole('dialog', { name: 'Move the other repositories away first' });
  await expect(dialog.getByRole('listitem')).toHaveText([join(folder, 'a new one'), join(folder, 'tools/helper')]);
  await expect(dialog.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await check(page, `${ui}-task-others-accept`);
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.getByText('Ready to review').first()).toBeVisible();
  expect(repo.git('rev-parse', branch)).toBe(start);

  await accept.click();
  // Saying so is not enough.
  renameSync(join(folder, 'a new one'), join(world.folder, 'moved-one'));
  await dialog.getByRole('button', { name: 'Moved, go on' }).click();
  await expect(dialog.getByRole('listitem')).toHaveText([join(folder, 'tools/helper')]);
  renameSync(join(folder, 'tools/helper'), join(world.folder, 'moved-two'));
  await dialog.getByRole('button', { name: 'Moved, go on' }).click();
  const last = page.getByRole('dialog', { name: 'Accept the result?' });
  await last.getByRole('textbox').fill('feat: make something');
  await last.getByRole('button', { name: 'Accept result', exact: true }).click();
  await expect(page.getByText(`The result is on ${branch}`)).toBeVisible();
  expect(repo.git('ls-tree', '-r', '--name-only', branch)).toBe('greeting.txt\nmade.txt');
});

test('another repository is deleted with a task only after it was shown', async ({ page, world, ui }) => {
  const { repo, folder } = await ready(page, world);
  other(folder, 'tools/helper', true);
  await page.getByRole('button', { name: 'Take back' }).click();
  const dialog = page.getByRole('dialog', { name: 'Take back everything this task did?' });
  const lost = dialog.getByRole('list', { name: /^Other Git repositories .*not in the backup/ });
  await expect(lost.getByRole('listitem')).toHaveText(['tools/helper']);
  await expect(dialog.getByRole('list', { name: '1 changed file' })).toContainText('made.txt');
  await expect(dialog.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await check(page, `${ui}-task-others-discard`);
  // One that has come since then is not deleted without another question.
  other(folder, 'a new one', false);
  await dialog.getByRole('button', { name: 'Take back' }).click();
  await expect(lost.getByRole('listitem')).toHaveText(['a new one', 'tools/helper']);
  expect(existsSync(join(folder, 'tools/helper/work.txt'))).toBe(true);
  await dialog.getByRole('button', { name: 'Take back' }).click();
  await expect(page.getByText('Everything is as before the task')).toBeVisible();
  expect(existsSync(folder)).toBe(false);
  expect(repo.git('branch', '--list', 'task/*')).toBe('');
});

/** A task whose folder has a submodule. The folder of the server is on this computer. */
async function withSubmodule(page: Page, world: World) {
  const shown = await ready(page, world);
  const server = join(world.folder, 'icons.git');
  shown.repo.git('clone', '-q', '--bare', '.', server);
  const git = (folder: string) => (...args: string[]) =>
    execFileSync('git', ['-c', 'user.name=Agent', '-c', 'user.email=a@example.com', '-c', 'commit.gpgsign=false', '-c', 'protocol.file.allow=always', ...args], { cwd: folder, encoding: 'utf8' }).trim();
  git(shown.folder)('submodule', '--quiet', 'add', server, 'icons');
  const place = join(shown.folder, 'icons');
  return { ...shown, place, inside: git(place) };
}

test('work in a submodule is not lost with the folder of a task', async ({ page, world, ui }) => {
  const { folder, place, inside, branch } = await withSubmodule(page, world);
  inside('commit', '-q', '--allow-empty', '-m', 'mine');
  writeFileSync(join(inside('rev-parse', '--absolute-git-dir'), 'info/exclude'), '.env\n');
  writeFileSync(join(place, '.env'), 'KEY=1\n');
  await page.getByRole('button', { name: 'Take back' }).click();
  const question = page.getByRole('dialog', { name: 'Take back everything this task did?' });
  const lost = question.getByRole('list', { name: /^Work in submodules .*not in the backup/ });
  await expect(lost.getByRole('listitem')).toHaveText(['icons: 1 commit not pushed · ignored files: .env']);
  await check(page, `${ui}-task-submodule-discard`);
  await question.getByRole('button', { name: 'Cancel' }).click();

  // Whoever takes the result over has to push it first.
  await page.getByRole('button', { name: 'Accept result', exact: true }).click();
  const wait = page.getByRole('dialog', { name: 'Push the work in the submodules first' });
  await expect(wait.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await check(page, `${ui}-task-submodule-accept`);
  inside('push', '-q', 'origin', 'HEAD:refs/heads/mine');
  await wait.getByRole('button', { name: 'Pushed, go on' }).click();
  const ignored = page.getByRole('dialog', { name: 'Ignored files are deleted, too' });
  await expect(ignored.getByRole('list', { name: folder }).getByRole('listitem')).toHaveText(['icons: ignored files: .env']);
  await check(page, `${ui}-task-submodule-ignored`);
  await ignored.getByRole('button', { name: 'Not needed, go on' }).click();
  const last = page.getByRole('dialog', { name: 'Accept the result?' });
  await last.getByRole('textbox').fill('feat: make something');
  await last.getByRole('button', { name: 'Accept result', exact: true }).click();
  await expect(page.getByText(`The result is on ${branch}`)).toBeVisible();
  expect(existsSync(folder)).toBe(false);
});

/** Pictures of a question on a phone and on a large screen. */
async function look(page: Page, name: string) {
  await onPhone(page, { width: 320, height: 640 }, () => check(page, `${name}-320`));
  await page.setViewportSize({ width: 1360, height: 860 });
  await check(page, `${name}-1360`);
}

test('ignored files are named before a result is accepted, and again if there are more', async ({ page, world, ui }) => {
  const { repo, folder, branch } = await ready(page, world, '.env\n*.log\nnode_modules\n');
  mkdirSync(join(folder, 'node_modules/x'), { recursive: true });
  writeFileSync(join(folder, 'node_modules/x/index.js'), '1\n');
  writeFileSync(join(folder, '.env'), 'KEY=1\n');
  await page.getByRole('button', { name: 'Accept result', exact: true }).click();
  const question = page.getByRole('dialog', { name: 'Ignored files are deleted, too' });
  await expect(question.getByRole('list', { name: folder }).getByRole('listitem')).toHaveText(['.env']);
  await expect(question).toContainText('They have no backup');
  await expect(question.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await question.getByRole('button', { name: 'Not needed, go on' }).click();
  const last = page.getByRole('dialog', { name: 'Accept the result?' });
  await last.getByRole('textbox').fill('feat: make something');
  // While the message is written, more of them appear.
  for (let at = 10; at < 32; at += 1) writeFileSync(join(folder, `${at}.log`), '1\n');
  await last.getByRole('button', { name: 'Accept result', exact: true }).click();
  await expect(question.getByRole('listitem')).toHaveCount(21);
  await expect(question.getByRole('listitem').last()).toHaveText('3 more');
  expect(existsSync(join(folder, '.env'))).toBe(true);
  await look(page, `${ui}-task-ignored-accept`);
  await question.getByRole('button', { name: 'Not needed, go on' }).click();
  // What was entered is still there.
  await expect(last.getByRole('textbox')).toHaveValue('feat: make something');
  await last.getByRole('button', { name: 'Accept result', exact: true }).click();
  await expect(page.getByText(`The result is on ${branch}`)).toBeVisible();
  expect(existsSync(folder)).toBe(false);
  expect(repo.git('ls-tree', '-r', '--name-only', branch)).toBe('.gitignore\ngreeting.txt\nmade.txt');
});

test('ignored files are named before a task is taken back, and again if there are more', async ({ page, world, ui }) => {
  const { folder } = await ready(page, world, '.env\n*.pdf\n');
  writeFileSync(join(folder, '.env'), 'KEY=1\n');
  await page.getByRole('button', { name: 'Take back' }).click();
  const dialog = page.getByRole('dialog', { name: 'Take back everything this task did?' });
  const lost = dialog.getByRole('list', { name: /^Ignored files .*not in the backup/ });
  await expect(lost.getByRole('listitem')).toHaveText(['.env']);
  await expect(dialog.getByRole('list', { name: '1 changed file' })).toContainText('made.txt');
  await expect(dialog.getByRole('button', { name: 'Cancel' })).toBeFocused();
  writeFileSync(join(folder, 'report.pdf'), '1\n');
  await dialog.getByRole('button', { name: 'Take back' }).click();
  await expect(lost.getByRole('listitem')).toHaveText(['.env', 'report.pdf']);
  expect(existsSync(join(folder, '.env'))).toBe(true);
  await look(page, `${ui}-task-ignored-discard`);
  await dialog.getByRole('button', { name: 'Take back' }).click();
  await expect(page.getByText('Everything is as before the task')).toBeVisible();
  expect(existsSync(folder)).toBe(false);
});

for (const language of ['zh-CN', 'de'] as const) {
  const words = JSON.parse(readFileSync(join(import.meta.dirname, `../src/i18n/${language}.json`), 'utf8')) as Record<string, string>;
  test(`the questions about ignored files fit: ${language}`, async ({ page, world, ui }) => {
    const { folder } = await ready(page, world, '.env\n*.log\n');
    for (let at = 10; at < 32; at += 1) writeFileSync(join(folder, `${at}.log`), '1\n');
    await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), language });
    await page.reload();
    await expect(page.locator('html')).toHaveAttribute('lang', language);
    await page.locator('[data-tour~="view-tasks"]:visible').first().click();
    for (const [does, title] of [['accept', 'ignored_title'], ['discard', 'discard_title']] as const) {
      await page.setViewportSize({ width: 1360, height: 860 });
      await page.getByRole('button', { name: words[does === 'accept' ? 'task.accept_result' : 'task.discard'], exact: true }).click();
      const question = page.getByRole('dialog', { name: words[`task.${title}`] });
      await expect(question.getByRole('listitem').filter({ hasText: words['task.ignored_more']!.replace('{{count}}', '2') })).toHaveCount(1);
      await look(page, `${ui}-task-ignored-${does}-${language}`);
      await question.getByRole('button', { name: words['common.cancel'], exact: true }).click();
      await expect(question).toHaveCount(0);
    }
  });
}
