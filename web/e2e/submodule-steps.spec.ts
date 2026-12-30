import { existsSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { InterfaceId } from '../src/api/types';
import { check } from './checks';
import { download, moved, note, PLACE, shop, unpushed, used } from './samples-submodules';
import { agree, call, expect, open, openTasks, openView, plan, Repo, speak, sync, test as base, type World } from './world';

// What a commit, a rehearsal, a push and a task say about submodules.

const test = base.extend({
  world: async ({ world }, use) => {
    world.env.OWO_GIT_AGENT_CODEX = join(import.meta.dirname, '../../crates/engine/tests/agents/codex');
    await use(world);
  },
});

const dialog = (page: Page) => page.getByRole('dialog').last();
const short = (commit: string) => commit.slice(0, 8);

/** A branch that is one commit further and notes the newest icons. */
function newer(repo: Repo, commit: string) {
  repo.git('switch', '-q', '-c', 'newer');
  moved(repo, commit);
  repo.git('switch', '-q', 'main');
}

async function switchTo(page: Page, ui: InterfaceId, name: string) {
  await openView(page, 'Branches and backups');
  const branch = page.getByRole('list', { name: 'On this computer' }).getByRole('listitem').filter({ hasText: name });
  if (ui === 'glass') await branch.getByRole('button').first().click();
  await page.getByRole('button', { name: /^Switch/ }).last().click();
}

test('a commit says how far a submodule goes', async ({ page, world, ui }) => {
  const { repo, versions, inside } = used(world);
  moved(repo, versions[2]!);
  await open(page, world, [repo]);
  await openView(page, 'History');
  await page.getByText(`chore: icons at ${short(versions[2]!)}`).first().click();
  const step = page.locator('.submodule-step');
  await expect(step).toContainText('2 commits forward');
  await expect(step).toContainText(`${short(versions[0]!)} → ${short(versions[2]!)}`);
  await expect(step.getByRole('listitem')).toHaveText([/feat: version 3/, /feat: version 2/]);
  await check(page, `steps-history-${ui}`);
  await page.getByText('feat: use the icons').first().click();
  // It has `.gitmodules` as well.
  await page.getByRole('list', { name: 'Files in this commit' }).getByText('图 标').click();
  await expect(step).toContainText(`A new submodule, at commit ${short(versions[0]!)}`);

  // What is staged goes back again. Changes inside do not belong to the project.
  repo.git('add', PLACE);
  inside.write('icon.txt', 'mine\n');
  await openView(page, 'Changes');
  await page.getByRole('list', { name: 'Staged', exact: true }).getByText('图 标').click();
  await expect(step).toContainText('2 commits back');
  await expect(step).toContainText('Commits it loses');
  await page.getByRole('list', { name: 'Not staged' }).getByText('图 标').click();
  await expect(step).toContainText('Files inside have changed');
});

test('says so where the commits in between are not here', async ({ page, world }) => {
  const { repo, versions } = shop(world);
  moved(repo, versions[2]!);
  await open(page, world, [repo]);
  await openView(page, 'History');
  await page.getByText(`chore: icons at ${short(versions[2]!)}`).first().click();
  await expect(page.locator('.submodule-step')).toContainText('the submodule is not downloaded');
});

test('a rehearsal names the submodules that have to follow', async ({ page, world, ui }) => {
  const { repo, versions, inside } = used(world);
  newer(repo, versions[2]!);
  await open(page, world, [repo]);
  const line = `${PLACE}: ${short(versions[0]!)} → ${short(versions[2]!)}`;
  const preview = await plan(page, ui, 'newer', 'main');
  await expect(preview).toContainText(line);
  await check(page, `steps-integrate-${ui}`);
  if (ui === 'classic') await page.keyboard.press('Escape');

  await switchTo(page, ui, 'newer');
  await expect(dialog(page)).toContainText('The project will use another commit of this submodule:');
  await expect(dialog(page)).toContainText(line);
  await expect(dialog(page)).toContainText('Their folders stay as they are for now');
  await expect(page.locator('.flip-ghost')).toHaveCount(0);
  await check(page, `steps-switch-${ui}`);
  await agree(page, 'Switch to newer');
  await expect.poll(() => repo.git('branch', '--show-current')).toBe('newer');
  expect(inside.git('rev-parse', 'HEAD')).toBe(versions[0]);
  await expect(page.locator('.submodule-bar')).toContainText('1 submodule has to be updated as well.');
});

test('a push warns if others could not download a submodule', async ({ page, world, ui }) => {
  const { repo, inside } = unpushed(world);
  await open(page, world, [repo]);
  const warning = '1 submodule has commits that are not pushed. Others can’t download it:';
  await sync(page, ui, 'Push');
  await expect(dialog(page)).toContainText(warning);
  await expect(dialog(page)).toContainText(`${PLACE}: 1 commit`);
  await expect(page.locator('.flip-ghost')).toHaveCount(0);
  await check(page, `steps-push-${ui}`);
  await agree(page, 'Cancel');

  // It is said even where nobody wants to see pictures.
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, rehearse: { on: false, without: [] } });
  await page.reload();
  await sync(page, ui, 'Push');
  await expect(dialog(page)).toContainText(warning);
  await agree(page, 'Cancel');

  inside.git('update-ref', 'refs/remotes/origin/mine', 'HEAD');
  await sync(page, ui, 'Push');
  await expect(dialog(page)).toContainText('Push main?');
  await expect(dialog(page)).not.toContainText(warning);
  await agree(page, 'Push');
  await expect.poll(() => repo.git('ls-remote', 'origin', 'main')).toContain(repo.git('rev-parse', 'HEAD'));
});

/** A task with a folder of its own. In there, a submodule has a commit and a file that are nowhere else. */
async function task(page: Page, world: World) {
  const { repo } = used(world);
  await open(page, world, [repo]);
  const { projects } = await call(page, 'GET', '/projects');
  await call(page, 'PUT', `/projects/${projects[0].id}`, { ...projects[0], agent_policy: 'allow' });
  const settings = { agent: 'codex', permission: 'auto', tree: true, push: false, model: null, check: null };
  const made = await call(page, 'POST', `/projects/${projects[0].id}/tasks`, { ...settings, text: 'make something' });
  await page.reload();
  await openTasks(page);
  await expect(page.getByText('Ready to review').first()).toBeVisible();
  const folder: string = made.tree.folder;
  download(world, folder);
  const inside = new Repo(join(folder, PLACE));
  inside.git('switch', '-q', '-c', 'mine');
  inside.write('icon.txt', 'by the agent\n');
  inside.commit('feat: icons of the agent');
  writeFileSync(join(inside.path, 'new.txt'), 'x\n');
  return { repo, folder, inside, branch: made.tree.branch as string };
}

test('a result waits until the work in a submodule is pushed', async ({ page, world, ui }) => {
  const { repo, folder, inside, branch } = await task(page, world);
  const start = repo.git('rev-parse', branch);
  await page.getByRole('button', { name: 'Accept result', exact: true }).click();
  const wait = page.getByRole('dialog', { name: 'Push the work in the submodules first' });
  await expect(wait.getByRole('listitem')).toHaveText([`${join(folder, PLACE)}: 1 commit not pushed · 1 file not committed`]);
  await expect(wait.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await check(page, `steps-task-accept-${ui}`);
  // Saying so is not enough.
  inside.git('update-ref', 'refs/remotes/origin/mine', 'HEAD');
  await wait.getByRole('button', { name: 'Pushed, go on' }).click();
  await expect(wait.getByRole('listitem')).toHaveText([`${join(folder, PLACE)}: 1 file not committed`]);
  expect(repo.git('rev-parse', branch)).toBe(start);
  inside.git('clean', '-q', '-f');
  await wait.getByRole('button', { name: 'Pushed, go on' }).click();
  const last = page.getByRole('dialog', { name: 'Accept the result?' });
  await last.getByRole('textbox').fill('feat: make something');
  await last.getByRole('button', { name: 'Accept result', exact: true }).click();
  await expect(page.getByText(`The result is on ${branch}`)).toBeVisible();
  expect(repo.git('rev-parse', `${branch}:${PLACE}`)).not.toBe(repo.git('rev-parse', `main:${PLACE}`));
});

test('ignored files of a submodule are only a question', async ({ page, world, ui }) => {
  const { folder, inside, branch } = await task(page, world);
  inside.git('update-ref', 'refs/remotes/origin/mine', 'HEAD');
  inside.git('clean', '-q', '-f');
  writeFileSync(join(inside.git('rev-parse', '--absolute-git-dir'), 'info/exclude'), '.env\n');
  inside.write('.env', 'KEY=1\n');
  await page.getByRole('button', { name: 'Accept result', exact: true }).click();
  const question = page.getByRole('dialog', { name: 'Ignored files are deleted, too' });
  await expect(question.getByRole('list', { name: folder }).getByRole('listitem')).toHaveText([`${PLACE}: ignored files: .env`]);
  await expect(question.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await check(page, `steps-task-ignored-${ui}`);
  await question.getByRole('button', { name: 'Not needed, go on' }).click();
  const last = page.getByRole('dialog', { name: 'Accept the result?' });
  await last.getByRole('textbox').fill('feat: make something');
  await last.getByRole('button', { name: 'Accept result', exact: true }).click();
  await expect(page.getByText(`The result is on ${branch}`)).toBeVisible();
  expect(existsSync(folder)).toBe(false);
});

test('work in a submodule is deleted with a task only after it was shown', async ({ page, world, ui }) => {
  const { folder, inside } = await task(page, world);
  await page.getByRole('button', { name: 'Take back' }).click();
  const question = page.getByRole('dialog', { name: 'Take back everything this task did?' });
  const lost = question.getByRole('list', { name: /^Work in submodules .*not in the backup/ });
  await expect(lost.getByRole('listitem')).toHaveText([`${PLACE}: 1 commit not pushed · 1 file not committed`]);
  await expect(question.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await check(page, `steps-task-discard-${ui}`);
  // More has come since then.
  inside.write('icon.txt', 'once more\n');
  inside.commit('feat: more icons');
  await question.getByRole('button', { name: 'Take back' }).click();
  await expect(lost.getByRole('listitem')).toContainText(['2 commits not pushed']);
  expect(existsSync(folder)).toBe(true);
  await question.getByRole('button', { name: 'Take back' }).click();
  await expect(page.getByText('Everything is as before the task')).toBeVisible();
  expect(existsSync(folder)).toBe(false);
});

for (const look of [
  { name: 'phone', width: 320, height: 640, scheme: 'dark' as const, language: 'de' as const },
  { name: 'half', width: 860, height: 700, scheme: 'dark' as const, language: 'zh-CN' as const },
]) {
  test(`steps fit on a ${look.name} screen`, async ({ page, world, ui }) => {
    const { repo, versions, inside } = unpushed(world);
    const words = {
      de: { push: /^Push/, more: 'Weitere Abgleich-Aktionen', changes: 'Änderungen' },
      'zh-CN': { push: /^推送/, more: '更多同步操作', changes: '改动' },
    }[look.language];
    inside.git('checkout', '-q', '--detach', versions[2]!);
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize(look);
    await open(page, world, [repo]);
    await speak(page, look.language);
    await openView(page, words.changes);
    await page.locator('.change-part').getByText('图 标').first().click();
    await expect(page.locator('.submodule-step li').first()).toBeVisible();
    await check(page, `steps-${look.name}-apart-${ui}`);
    note(repo, PLACE, versions[2]!);
    repo.git('commit', '-q', '-m', 'chore: newer icons');
    await page.reload();
    const push = page.getByRole('button', { name: words.push });
    const more = page.getByRole('button', { name: words.more });
    await expect(push.or(more).first()).toBeVisible();
    if (!(await push.first().isVisible())) {
      await more.click();
      await page.getByRole('menuitem', { name: words.push }).click();
    } else {
      await push.first().click();
    }
    await expect(dialog(page).locator('.rehearsal__alarm').first()).toBeVisible();
    await expect(page.locator('.flip-ghost')).toHaveCount(0);
    await check(page, `steps-${look.name}-push-${ui}`);
  });
}
