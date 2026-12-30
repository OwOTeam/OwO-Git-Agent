import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { agree, call, expect, open, openView, test, type Repo, type World } from './world';

/** Holds back what the page sends there, and counts it. */
async function hold(page: Page, address: string | RegExp) {
  let letGo = () => {};
  const held = new Promise<void>((resolve) => (letGo = resolve));
  const state = { sent: 0, letGo: () => letGo() };
  await page.route(address, async (route) => {
    if (route.request().method() === 'GET') return route.continue();
    state.sent += 1;
    await held;
    await route.continue();
  });
  return state;
}

/** A project with a server that has nothing new. */
function shop(world: World) {
  const repo = world.repo('shop');
  repo.write('menu.txt', 'soup\n');
  repo.commit('feat: start');
  const server = world.repo('server');
  server.git('config', 'core.bare', 'true');
  repo.git('remote', 'add', 'origin', server.path);
  repo.git('push', '-q', '-u', 'origin', 'main:main');
  return repo;
}

test('a button keeps the focus while it is busy and afterwards, and works only once', async ({ page, world, ui }) => {
  await open(page, world, [shop(world)]);
  const fetching = await hold(page, '**/api/v1/projects/*/fetch');
  const button = page.getByRole('button', { name: 'Fetch', exact: true });
  await button.focus();
  await page.keyboard.press('Enter');
  await expect(button).toHaveAttribute('aria-busy', 'true');
  await expect(button).toBeDisabled();
  await expect(button).toBeFocused();
  await settled(page);
  await check(page, `${ui}-busy-button`);

  // By keyboard and by mouse: it stays where it is, and nothing is sent again.
  await page.keyboard.press('Enter');
  await page.keyboard.press('Space');
  await button.click({ force: true });
  await expect(button).toBeFocused();
  expect(fetching.sent).toBe(1);

  fetching.letGo();
  await expect(button).toBeEnabled();
  await expect(button).toBeFocused();
  expect(fetching.sent).toBe(1);
  await page.keyboard.press('Enter');
  await expect.poll(() => fetching.sent).toBe(2);
});

/** As it is for everybody who has not turned it off: each change is asked about. */
async function askFirst(page: Page) {
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, confirm_changes: true });
  await page.reload();
}

/** Holds a key down. The computer repeats it until it is let go. */
async function holdKey(page: Page, key: string, until: () => Promise<unknown>) {
  await page.keyboard.down(key);
  await until();
  for (let time = 0; time < 5; time++) await page.keyboard.down(key);
}

/** Its server has a commit that is not here. */
function behind(repo: Repo) {
  repo.write('menu.txt', 'stew\n');
  repo.commit('feat: change the soup');
  repo.git('push', '-q');
  repo.git('reset', '-q', '--hard', 'HEAD~1');
  repo.git('update-ref', 'refs/remotes/origin/main', 'HEAD');
}

test('a key that is held presses once, and never what comes after it', async ({ page, world, ui }) => {
  const repo = shop(world);
  behind(repo);
  await open(page, world, [repo]);
  const before = repo.git('rev-parse', 'HEAD');
  const asking = await hold(page, '**/api/v1/projects/*/forecast');
  asking.letGo();
  const pull = page.getByRole('button', { name: 'Pull 1', exact: true });

  // In one interface the button that has fetched is the one that pulls now.
  await page.getByRole('button', { name: 'Fetch', exact: true }).focus();
  await holdKey(page, 'Enter', () => expect(pull).toBeEnabled());
  expect(asking.sent).toBe(0);
  await page.keyboard.up('Enter');

  // The question has the focus on its answer, and nobody has read it yet.
  await pull.focus();
  await holdKey(page, 'Enter', () => expect(page.getByRole('dialog')).toBeVisible());
  await page.keyboard.up('Enter');
  await expect(page.getByRole('dialog')).toHaveCount(1);
  expect(asking.sent).toBe(1);
  expect(repo.git('rev-parse', 'HEAD')).toBe(before);
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);

  // The space bar presses when it is let go, and only what it was pressed on.
  await expect(pull).toBeEnabled();
  await pull.focus();
  await holdKey(page, 'Space', async () => undefined);
  expect(asking.sent).toBe(1);
  await page.keyboard.up('Space');
  await expect(page.getByRole('dialog')).toHaveCount(1);
  expect(repo.git('rev-parse', 'HEAD')).toBe(before);
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);

  if (ui !== 'glass') return;
  // A menu that opens has the focus on its first entry, which is no shared button.
  const fetching = await hold(page, '**/api/v1/projects/*/fetch');
  await page.getByRole('button', { name: 'More ways to sync' }).focus();
  await holdKey(page, 'Enter', () => expect(page.getByRole('menuitem').first()).toBeFocused());
  await expect(page.getByRole('menuitem').first()).toBeVisible();
  await page.keyboard.up('Enter');
  expect(fetching.sent).toBe(0);
});

test('a button with nothing left to do keeps the focus until one goes on', async ({ page, world }) => {
  const repo = shop(world);
  repo.write('menu.txt', 'soup 4.50\n');
  repo.git('add', 'menu.txt');
  repo.write('later.txt', 'later\n');
  await open(page, world, [repo]);
  await askFirst(page);
  await openView(page, 'Changes');
  await page.getByLabel('Commit message').fill('feat: raise the price');
  const button = page.locator('button[type=submit]').filter({ hasText: 'Commit' });
  await button.focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog')).toBeVisible();
  // The one behind the question, which has a button of the same name.
  await expect(button.first()).not.toHaveAttribute('aria-busy', 'true');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  await expect(button).toBeFocused();
  await page.keyboard.press('Enter');
  await agree(page, 'Commit');
  await expect(page.getByLabel('Commit message')).toHaveValue('');
  await expect(button).toBeDisabled();
  await expect(button).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  // Nobody comes back to it by keyboard while there is nothing to commit.
  await page.keyboard.press('Shift+Tab');
  await expect(button).not.toBeFocused();
  await expect(button).toHaveAttribute('disabled', '');
  expect(repo.git('rev-list', '--count', 'HEAD')).toBe('2');
});

test('Enter in a form sends it once', async ({ page, world }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  await openView(page, 'Branches and backups');
  const asking = await hold(page, '**/api/v1/projects/*/forecast');
  await page.getByLabel('Name of a new branch starting at main').fill('fix/prices');
  for (let time = 0; time < 3; time++) await page.keyboard.press('Enter');
  await expect(page.locator('button[type=submit][aria-busy=true]')).toBeVisible();
  await page.keyboard.press('Enter');
  expect(asking.sent).toBe(1);
  asking.letGo();
  await expect(page.getByRole('dialog')).toHaveCount(1);
  expect(asking.sent).toBe(1);
  await agree(page, 'Create and switch to fix/prices');
  await expect.poll(() => repo.git('branch', '--list', 'fix/prices')).toContain('fix/prices');
  await expect(page.locator('button[aria-busy=true]')).toHaveCount(0);
  // One that was only late would have asked again by now.
  await settled(page);
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(asking.sent).toBe(1);
});

test('Enter in a window with its button below sends it once', async ({ page, world }) => {
  const repo = shop(world);
  repo.git('branch', 'fix/prices');
  await open(page, world, [repo]);
  await openView(page, 'Branches and backups');
  await page.getByText('fix/prices', { exact: true }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Open in a new worktree' }).click();
  const making = await hold(page, '**/api/v1/projects/*/trees');
  const folder = page.getByRole('dialog').getByLabel('Folder');
  await expect(folder).toHaveValue(/prices/);
  await folder.focus();
  for (let time = 0; time < 3; time++) await page.keyboard.press('Enter');
  await expect(page.getByRole('dialog').getByRole('button', { name: 'Create' })).toHaveAttribute('aria-busy', 'true');
  expect(making.sent).toBe(1);
  making.letGo();
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(making.sent).toBe(1);
});

test('the keys for saving save once', async ({ page, world }) => {
  const repo = shop(world);
  repo.write('menu.txt', 'stew\n');
  await open(page, world, [repo]);
  await askFirst(page);
  await openView(page, 'Changes');
  await page.getByRole('cell', { name: 'stew' }).dblclick();
  const field = page.getByLabel('Lines of the file');
  await field.fill('stew 5.20');
  const saving = await hold(page, '**/api/v1/projects/*/edit');
  await field.press('ControlOrMeta+Enter');
  await agree(page, 'Save');
  await expect(page.locator('.editor button[aria-busy=true]')).toBeVisible();
  await field.press('ControlOrMeta+Enter');
  await field.press('ControlOrMeta+s');
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(saving.sent).toBe(1);
  saving.letGo();
  await expect(field).toHaveCount(0);
  await expect(page.getByRole('dialog')).toHaveCount(0);
  expect(repo.read('menu.txt')).toBe('stew 5.20\n');
  expect(saving.sent).toBe(1);
});

test('a switch keeps the focus while it is saved, and the next one is one Tab away', async ({ page, world, ui }) => {
  for (const agent of ['.claude', '.codex']) {
    const folder = join(world.folder, 'home/user', agent, 'skills/notes');
    mkdirSync(folder, { recursive: true });
    writeFileSync(join(folder, 'SKILL.md'), '---\nname: notes\ndescription: Writes notes.\n---\n');
  }
  await open(page, world, [shop(world)]);
  await page.keyboard.press('Control+,');
  await page.getByRole('tab', { name: 'Skills' }).click();
  const saving = await hold(page, '**/api/v1/skill-states*');
  const [claude, codex] = ['Claude Code', 'Codex'].map((agent) => page.getByRole('switch', { name: `notes in ${agent}` }));
  await expect(claude!).toBeChecked();
  await claude!.focus();
  await page.keyboard.press('Space');
  await expect(claude!).toHaveAttribute('aria-busy', 'true');
  await expect(claude!).toBeDisabled();
  await expect(claude!).toBeFocused();
  await settled(page);
  await check(page, `${ui}-busy-switch`);

  // By keyboard and by mouse: nothing changes, and nothing is sent again.
  await page.keyboard.press('Space');
  await claude!.click({ force: true });
  await codex!.click({ force: true });
  await expect(claude!).toBeChecked();
  await expect(codex!).toBeChecked();
  expect(saving.sent).toBe(1);

  await claude!.focus();
  saving.letGo();
  await expect(claude!).toBeEnabled();
  await expect(claude!).not.toBeChecked();
  await expect(claude!).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(codex!).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await page.keyboard.press('Space');
  await expect(claude!).toBeChecked();
  await expect.poll(() => saving.sent).toBe(2);
});

test('a box keeps the focus while it is saved', async ({ page, world, ui }) => {
  const repo = shop(world);
  repo.write('docs/plans/window.md', '# A window\n- [ ] one\n');
  repo.write('docs/plans/menu.md', '# A menu\n- [ ] one\n');
  repo.commit('docs: plans');
  await open(page, world, [repo]);
  await openView(page, 'Board');
  await page.getByRole('button', { name: 'Plan files' }).click();
  const [menu, plan] = ['menu', 'window'].map((name) => page.getByRole('checkbox', { name: `docs/plans/${name}.md` }));
  await expect(menu!).toBeEnabled();
  const saving = await hold(page, '**/api/v1/projects/*/board/scan');
  await menu!.focus();
  await page.keyboard.press('Space');
  await expect(menu!).toHaveAttribute('aria-busy', 'true');
  // What was chosen is shown at once.
  await expect(menu!).toBeChecked();
  await expect(menu!).toBeFocused();
  await settled(page);
  await check(page, `${ui}-busy-box`);
  await page.keyboard.press('Space');
  await plan!.click({ force: true });
  await expect(menu!).toBeChecked();
  await expect(plan!).not.toBeChecked();
  expect(saving.sent).toBe(1);
  await menu!.focus();
  saving.letGo();
  await expect(menu!).toBeEnabled();
  await expect(menu!).toBeFocused();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Space');
  await expect(plan!).toBeChecked();
  await expect(menu!).toBeChecked();
  await expect.poll(() => saving.sent).toBe(2);
});
