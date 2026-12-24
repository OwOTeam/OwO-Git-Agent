import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { agree, diverged, expect, open, test, useModel } from './world';

// Behaviour that only this interface has: panels, menu and one side at a time.
test.skip(({ ui }) => ui !== 'glass', 'belongs to the glass interface');

const focused = (page: Page) =>
  page.evaluate(() => {
    const element = document.activeElement!;
    return element.getAttribute('aria-label') ?? element.id ?? element.textContent;
  });

test('everyday work needs no mouse', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Stage a.txt' }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('list', { name: 'Staged', exact: true })).toBeVisible();
  await page.getByLabel('Commit message').focus();
  await page.keyboard.type('feat: by keyboard');
  await page.keyboard.press('Control+Enter');
  await expect(page.getByText('Committed', { exact: true })).toBeVisible();
  await page.getByRole('tab', { name: 'Changes' }).focus();
  await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('tab', { name: 'History' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByRole('heading', { name: 'feat: by keyboard' })).toBeVisible();
});

test('Escape closes one layer at a time and the focus finds its way back', async ({ page, world }) => {
  const repo = world.repo('precious');
  await open(page, world, [repo]);
  const row = page.getByRole('navigation').getByRole('listitem');
  await row.hover();
  await row.getByRole('button', { name: 'Settings for precious' }).click();
  const panel = page.getByRole('dialog', { name: 'precious', exact: true });
  await expect(panel).toBeVisible();
  expect(await focused(page)).toBe('sheet-title');
  // Nothing behind the panel can be reached.
  await expect(page.locator('.body')).toHaveAttribute('inert', '');
  await panel.getByRole('button', { name: 'Remove from list' }).click();
  const alert = page.getByRole('dialog', { name: 'Remove precious from the list?' });
  await expect(alert.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await check(page, 'glass-state-alert');
  await page.keyboard.press('Escape');
  await expect(alert).toBeHidden();
  await expect(panel).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(panel).toBeHidden();
  await expect.poll(() => focused(page)).toBe('Settings for precious');
});

test('the sync button offers what makes sense next', async ({ page, world }) => {
  const repo = world.repo('app');
  repo.write('a.txt', '1\n');
  repo.commit('init');
  const remote = `${world.folder}/remote.git`;
  repo.git('clone', '-q', '--bare', '.', remote);
  repo.git('remote', 'add', 'origin', remote);
  repo.git('fetch', '-q');
  repo.git('branch', '-q', '--set-upstream-to=origin/main');
  repo.write('b.txt', '1\n');
  repo.commit('mine');
  await open(page, world, [repo]);
  await expect(page.getByRole('button', { name: 'Push 1' })).toBeVisible();
  const more = page.getByRole('button', { name: 'More ways to sync' });
  await more.press('Enter');
  await expect(page.getByRole('menuitem', { name: 'Fetch' })).toBeFocused();
  await check(page, 'glass-state-menu');
  await page.keyboard.press('ArrowDown');
  await expect(page.getByRole('menuitem', { name: 'Pull' })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(more).toBeFocused();
  await page.getByRole('button', { name: 'Push 1' }).click();
  await agree(page, 'Push');
  await expect(page.getByText('Pushed', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Fetch', exact: true })).toBeVisible();
});

test('the toolbar does not need another row because a number appears', async ({ page, world }) => {
  const repo = world.repo('online-shop');
  repo.write('a.txt', 'a\n');
  repo.commit('feat: start');
  await page.setViewportSize({ width: 1360, height: 860 });
  await open(page, world, [repo]);
  const height = () => page.locator('.top').evaluate((bar) => (bar as HTMLElement).offsetHeight);
  await expect(page.locator('.top').getByRole('tab')).toHaveCount(7);
  await settled(page);
  const before = await height();
  for (let at = 0; at < 12; at++) repo.write(`new-${at}.txt`, 'x\n');
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect(page.getByRole('tab', { name: 'Changes 12' })).toBeVisible();
  await settled(page);
  expect(await height()).toBe(before);
});

test('a conversation replaces the list and leaves the right side alone', async ({ page, world, model }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  await open(page, world, [repo]);
  await useModel(page, model);
  const right = page.getByRole('region', { name: 'Changes in a.txt' });
  await expect(right).toBeVisible();
  await settled(page);
  const before = await right.boundingBox();
  model.reply = 'There is one new file, a.txt. It is not staged yet.';
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await expect(page.getByLabel('Your question')).toBeFocused();
  await page.keyboard.type('What is new?');
  await page.keyboard.press('Enter');
  await expect(page.getByText('It is not staged yet.')).toBeVisible();
  // Who wrote it is said in words, too.
  await expect(page.getByText('AI, please check')).toBeVisible();
  expect(await right.boundingBox()).toEqual(before);
  await check(page, 'glass-state-conversation');
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await expect(page.getByLabel('Commit message')).toBeVisible();
  // Coming back, the conversation is still there.
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await expect(page.getByText('It is not staged yet.')).toBeVisible();
});

test('on a phone one side is shown and "Back" leads to the list', async ({ page, world }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  const repo = diverged(world);
  await open(page, world, [repo]);
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: /feat: greet from main/ }).click();
  await expect(page.getByRole('list', { name: 'History' })).toBeHidden();
  await expect(page.getByRole('heading', { name: 'feat: greet from main' })).toBeVisible();
  await page.getByRole('button', { name: 'Back' }).click();
  await expect(page.getByRole('list', { name: 'History' })).toBeVisible();
  // The project list covers the content and can always be closed again.
  await page.getByRole('button', { name: 'Show projects' }).click();
  await expect(page.getByRole('navigation', { name: 'Projects' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('navigation', { name: 'Projects' })).toBeHidden();
  await expect(page.getByRole('button', { name: 'Show projects' })).toBeFocused();
});

test('AI suggestions are marked and the quick switcher opens', async ({ page, world, model }) => {
  await page.emulateMedia({ colorScheme: 'dark' });
  const repo = diverged(world, 'online-shop');
  try {
    repo.git('merge', 'main');
  } catch {
    // Conflicts are the point.
  }
  model.reply = JSON.stringify({
    summary: 'Both sides changed the greeting. The texts can be combined.',
    checks: ['Run the greeting test'],
    conflicts: [{ number: 1, choice: 'custom', content: 'hello from topic and main', reason: 'Keeps both.', confidence: 'low' }],
  });
  await open(page, world, [repo, world.repo('notes'), world.repo('orders')]);
  await useModel(page, model);
  await page.getByRole('button', { name: 'Suggest with AI' }).click();
  await expect(page.getByLabel('Result')).toHaveValue('hello from topic and main\n');
  await check(page, 'glass-state-suggestion');
  await page.keyboard.press('Control+k');
  await page.keyboard.type('o');
  await expect(page.getByRole('option')).toHaveCount(3);
  await check(page, 'glass-state-switcher');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { level: 1 })).not.toHaveText('online-shop');
});
