import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { call, expect, open, openView, test as base, type World } from './world';

const test = base.extend({
  world: async ({ world }, use) => {
    world.env.OWO_GIT_AGENT_CODEX = join(import.meta.dirname, '../../crates/engine/tests/agents/codex');
    await use(world);
  },
});

/** A task that made a file in a folder of its own and has ended its turn. */
async function ready(page: Page, world: World) {
  const repo = world.repo('shop');
  repo.write('greeting.txt', 'hi\n');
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
  const accept = page.getByRole('button', { name: 'Accept', exact: true });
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
  await last.getByRole('button', { name: 'Accept', exact: true }).click();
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
  await page.getByRole('button', { name: 'Accept', exact: true }).click();
  const wait = page.getByRole('dialog', { name: 'Push the work in the submodules first' });
  await expect(wait.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await check(page, `${ui}-task-submodule-accept`);
  inside('push', '-q', 'origin', 'HEAD:refs/heads/mine');
  await wait.getByRole('button', { name: 'Pushed, go on' }).click();
  const ignored = page.getByRole('dialog', { name: 'Ignored files in submodules are deleted, too' });
  await expect(ignored.getByRole('listitem')).toHaveText([`${place}: ignored files: .env`]);
  await check(page, `${ui}-task-submodule-ignored`);
  await ignored.getByRole('button', { name: 'Not needed, go on' }).click();
  const last = page.getByRole('dialog', { name: 'Accept the result?' });
  await last.getByRole('textbox').fill('feat: make something');
  await last.getByRole('button', { name: 'Accept', exact: true }).click();
  await expect(page.getByText(`The result is on ${branch}`)).toBeVisible();
  expect(existsSync(folder)).toBe(false);
});
