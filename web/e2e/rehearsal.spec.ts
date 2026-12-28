import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { call, expect, open, openView, test as base, type World } from './world';

const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');

const test = base.extend({
  world: async ({ world }, use) => {
    world.env.OWO_GIT_AGENT_CLAUDE = join(AGENTS, 'claude');
    await use(world);
  },
});

/** `topic` (current) has two commits that `main` does not have, and the other way round. */
async function start(page: Page, world: World) {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  repo.git('switch', '-q', '-c', 'topic');
  for (const name of ['cart', 'coupon']) {
    repo.write(`${name}.txt`, 'x\n');
    repo.commit(`feat: add ${name}`);
  }
  repo.git('switch', '-q', 'main');
  repo.write('b.txt', '2\n');
  repo.commit('fix: rounding');
  repo.git('switch', '-q', 'topic');
  await open(page, world, [repo]);
  const { projects } = await call(page, 'GET', '/projects');
  await call(page, 'PUT', `/projects/${projects[0].id}`, { ...projects[0], ai_policy: 'allow', agent_policy: 'allow' });
  // Its message about what is left would lie on what the agent may do, sometimes before the click and sometimes after.
  await call(page, 'PUT', '/plans/claude', { watched: false, threshold: null });
  await page.reload();
  await openView(page, 'Tasks');
  return repo;
}

async function wish(page: Page, commands: string) {
  await page.getByRole('textbox', { name: 'What should be done?' }).fill(commands);
  await page.getByRole('group', { name: 'Agent' }).getByRole('button', { name: 'Claude Code' }).click();
  await page.getByRole('group', { name: 'Permissions' }).getByRole('button', { name: 'Ask me' }).click();
  await page.getByRole('button', { name: 'Start task', exact: true }).click();
}

const question = (page: Page, what: string) => page.getByRole('alert').filter({ hasText: `Claude Code wants to: ${what}` });
const dots = (page: Page) => page.getByRole('alert').locator('.stage-rows li');

test('plays a rebase before it happens, and carries it out', async ({ page, world, ui }) => {
  const repo = await start(page, world);
  const before = repo.git('rev-parse', 'topic');
  await wish(page, 'git rebase main');
  // One question, although the agent would also have to ask about the command.
  await expect(question(page, 'Rebase')).toBeVisible();
  await expect(page.getByRole('alert')).toHaveCount(1);
  // Both branches are there from the beginning, next to each other.
  await expect(dots(page)).toHaveCount(4);
  const own = dots(page).filter({ hasText: 'feat: add coupon' });
  // By itself it goes on to what comes afterwards: one line, with `main` below.
  await expect(page.getByRole('button', { name: 'After', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await expect(dots(page).nth(0)).toContainText('feat: add coupon');
  await expect(dots(page).nth(2)).toContainText('fix: rounding');
  await expect(page.locator('.flip-ghost')).toHaveCount(0);
  await check(page, `${ui}-rehearsal-rebase`);
  await page.getByRole('group', { name: 'Moment' }).getByRole('button', { name: 'Before' }).click();
  await expect(page.getByRole('group', { name: 'Before', exact: true })).toBeVisible();
  await expect(own).toHaveCount(1);
  await page.getByRole('button', { name: 'Play again' }).click();
  await expect(page.getByRole('group', { name: 'After', exact: true })).toBeVisible();
  expect(repo.git('rev-parse', 'topic')).toBe(before);

  await page.getByRole('button', { name: 'Go ahead' }).click();
  await expect(page.getByText('worked')).toBeVisible();
  await expect(page.getByText('Allowed: Rebase')).toBeVisible();
  expect(repo.git('merge-base', 'topic', 'main')).toBe(repo.git('rev-parse', 'main'));
  expect(repo.git('for-each-ref', 'refs/owo-backup')).toContain('/task/');
});

test('files move from staged into the commit, and a refusal changes nothing', async ({ page, world, ui }) => {
  const repo = await start(page, world);
  repo.write('new.txt', 'new\n');
  await wish(page, "git add new.txt\ngit commit -m 'feat: new'\ngit reset --hard HEAD~1");
  await expect(question(page, 'Stage files')).toBeVisible();
  await expect(page.locator('.stage-files').first()).toContainText('new.txt');
  await expect(page.locator('.stage-files').nth(1)).toContainText('new.txt');
  await page.getByRole('button', { name: 'Go ahead' }).click();
  await expect(question(page, 'Commit')).toBeVisible();
  await expect(dots(page).first()).toContainText('feat: new');
  await expect(page.locator('.flip-ghost')).toHaveCount(0);
  await check(page, `${ui}-rehearsal-commit`);
  await page.getByRole('button', { name: 'Go ahead' }).click();
  await expect(question(page, 'Reset')).toContainText('1 commit is no longer on any branch');
  await page.getByRole('button', { name: 'Don’t' }).click();
  await expect(page.getByText(/failed fatal: The user looked at the preview and said no/)).toBeVisible();
  expect(repo.git('log', '-1', '--format=%s')).toBe('feat: new');
});

test('a file keeps its look while it leaves the picture', async ({ page, world }) => {
  const repo = await start(page, world);
  repo.write('left.txt', 'new\n');
  await wish(page, 'git stash push --include-untracked');
  await expect(page.locator('.stage-files').first()).toBeVisible();
  await expect(page.locator('.flip-ghost')).toHaveCount(0);
  const looks = page.evaluate(
    () =>
      new Promise<string>((resolve) => {
        new MutationObserver((records) => {
          for (const node of records.flatMap((record) => [...record.addedNodes])) {
            const leaves = node instanceof HTMLElement && node.classList.contains('flip-ghost');
            if (leaves && node.textContent!.includes('left.txt')) resolve(getComputedStyle(node).display);
          }
        }).observe(document.body, { childList: true, subtree: true });
      }),
  );
  await page.getByRole('button', { name: 'Play again' }).click();
  expect(await looks).toBe('flex');
});

test('a commit with a password in it is asked about, also without previews', async ({ page, world, ui }) => {
  const repo = await start(page, world);
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, rehearse: { ...settings.rehearse, on: false } });
  const password = ['hunter2', 'kept', 'private'].join('-');
  repo.write('config.yaml', `name: shop\npassword: ${password}\n`);
  await wish(page, "git add config.yaml\ngit commit -m 'feat: settings'");
  // Claude Code itself asks for each command. Without previews, nobody else
  // does, as long as nothing is wrong.
  const allow = async (command: string) =>
    page.getByRole('alert').filter({ hasText: command }).getByRole('button', { name: 'Allow' }).click();
  await allow('git add');
  await allow('git commit');
  const asked = question(page, 'Commit');
  await expect(asked).toContainText('This contains what looks like a secret:');
  await expect(asked.locator('.rehearsal__secrets li')).toHaveText(/config\.yaml.*line 2/i);
  await expect(page.getByText(password)).toHaveCount(0);
  await expect(page.locator('.flip-ghost')).toHaveCount(0);
  await check(page, `${ui}-rehearsal-secrets`);
  await page.getByRole('button', { name: 'Don’t' }).click();
  await expect(page.getByText(/failed fatal: The user looked at the preview and said no/)).toBeVisible();
  expect(repo.git('log', '-1', '--format=%s')).toBe('feat: add coupon');
});

test('each operation has a switch, and one is for all of them', async ({ page, world, ui }) => {
  const repo = await start(page, world);
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByRole('tab', { name: 'AI services' }).click();
  await page.getByRole('switch', { name: 'Tags' }).uncheck();
  await check(page, `${ui}-rehearsal-settings`);
  await page.keyboard.press('Escape');
  await wish(page, 'git tag v1\ngit tag -d v1 && git branch extra');
  // The tag is made at once. What a shell puts together is asked as a whole, and then each part.
  await expect(page.getByRole('alert').filter({ hasText: 'git tag v1' })).toBeVisible();
  await page.getByRole('button', { name: 'Allow' }).click();
  await expect(page.getByRole('alert').filter({ hasText: 'git branch extra' })).toBeVisible();
  expect(repo.git('tag')).toBe('v1');
  await page.getByRole('button', { name: 'Allow' }).click();
  await expect(question(page, 'Change branches')).toBeVisible();
  // Turned off in the meantime: the next one is not asked about.
  await page.getByRole('button', { name: 'Go ahead' }).click();
  await expect(page.getByText('Ready to review').first()).toBeVisible();
  expect(repo.git('branch', '--list', 'extra')).toContain('extra');
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, rehearse: { on: false, without: [] } });
  await page.getByRole('textbox', { name: 'What should be different?' }).fill('git branch another');
  await page.getByRole('button', { name: 'Send' }).click();
  // The permission of the agent itself still counts.
  await page.getByRole('alert').getByRole('button', { name: 'Allow' }).click();
  await expect(page.getByText('Ready to review').first()).toBeVisible();
  expect(repo.git('branch', '--list', 'another')).toContain('another');
});

test('a short name for a line of the shell does not get around the question', async ({ page, world }) => {
  const repo = await start(page, world);
  repo.git('config', 'alias.boom', '!git branch extra');
  await wish(page, 'git boom');
  // The service does not know the name, so it is asked about as it is.
  await page.getByRole('alert').filter({ hasText: 'git boom' }).getByRole('button', { name: 'Allow' }).click();
  // Then comes what it stands for, before any of it runs.
  const inner = page.getByRole('alert').filter({ hasText: 'git branch extra' });
  await expect(inner).toBeVisible();
  await expect(inner).toContainText('starts other programs');
  expect(repo.git('branch', '--list', 'extra')).toBe('');
  await inner.getByRole('button', { name: 'Go ahead' }).click();
  await expect.poll(() => repo.git('branch', '--list', 'extra')).toContain('extra');
});

test('without movement, before and after stand next to each other', async ({ page, world, ui }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const repo = await start(page, world);
  repo.git('switch', '-q', 'main');
  repo.write('cart.txt', 'other\n');
  repo.commit('feat: another cart');
  await wish(page, 'git merge topic');
  await expect(question(page, 'Merge')).toContainText('Conflict in cart.txt');
  await expect(page.getByRole('group', { name: 'Before' })).toBeVisible();
  await expect(page.getByRole('group', { name: 'After' })).toBeVisible();
  await check(page, `${ui}-rehearsal-still`);
});
