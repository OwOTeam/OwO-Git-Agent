import type { Page } from '@playwright/test';
import type { Update } from '../src/api/types';
import own from '../package.json' with { type: 'json' };
import { check } from './checks';
import { test, type Outside } from './outside';
import { call, diverged, expect, open } from './world';

const NOTES = '## Better\n\n- The history opens faster\n- **Pull requests** show their checks';

function offer(outside: Outside) {
  const page = 'https://github.com/OwOTeam/OwO-Git-Agent/releases/tag/v9.1.0';
  outside.latest = { tag_name: 'v9.1.0', body: NOTES, html_url: page, published_at: '2026-12-23T09:00:00Z', assets: [] };
}

const settings = (page: Page) => page.locator('[data-tour="settings"]').filter({ visible: true }).first();

/** On a narrow screen, the list of projects is a drawer. */
async function showSide(page: Page) {
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  if (await settings(page).isHidden()) await page.getByRole('button', { name: /^(Show projects|显示项目列表|Projekte anzeigen)$/ }).click();
}

/** Stands for an installed program, which the one under test is not. */
class Installed {
  readonly calls: string[] = [];
  starts = false;
  gone = false;
  now: Update = {
    version: own.version,
    checked_at: new Date().toISOString(),
    found: {
      version: '9.1.0',
      notes: NOTES,
      page: 'https://github.com/OwOTeam/OwO-Git-Agent/releases/tag/v9.1.0',
      published_at: '2026-12-23T09:00:00Z',
      archive: { package: 'a', name: 'a.tar.gz', url: '', signature_url: '', size: 98_000_000 },
    },
    told: true,
    result: null,
    replaces_itself: true,
    can_install: true,
    progress: null,
    problem: null,
  };

  static async on(page: Page) {
    const installed = new Installed();
    await page.route(/\/api\/v1\/(update|autostart|health)/, async (route) => {
      if (installed.gone) return route.abort();
      const name = `${route.request().method()} ${new URL(route.request().url()).pathname.slice('/api/v1'.length)}`;
      if (!name.startsWith('GET')) installed.calls.push(name);
      if (name === 'PUT /autostart') installed.starts = route.request().postDataJSON().on;
      if (name === 'POST /update/install') installed.now.progress = { stage: 'downloading', received: 0, total: 98_000_000 };
      if (name === 'DELETE /update/install') installed.now.progress = null;
      if (name === 'POST /update/seen' && installed.now.result) installed.now.result.seen = true;
      if (name.endsWith('/autostart')) return route.fulfill({ json: { available: true, on: installed.starts } });
      if (name.startsWith('DELETE') || name === 'POST /update/seen') return route.fulfill({ status: 204 });
      return route.fulfill({ json: installed.now });
    });
    return installed;
  }
}

test('tells once of a new version, and where to get it', async ({ page, world, outside }) => {
  await open(page, world, [diverged(world)]);
  await expect(settings(page)).toHaveAccessibleName('Settings');
  await settings(page).click();
  offer(outside);
  await expect(page.getByText('Has not looked for a new version yet.')).toBeVisible();
  await page.getByRole('button', { name: 'Check for updates' }).click();
  await expect(page.getByRole('button', { name: 'Take a look' })).toBeVisible();
  // This program was not installed, so it does not offer to replace itself.
  await expect(page.getByRole('link', { name: 'Go to the download' })).toHaveAttribute('href', /releases\/tag\/v9\.1\.0$/);
  await expect(page.getByRole('button', { name: 'Update and restart' })).toBeHidden();
  await expect(page.getByLabel('Start when I sign in')).toBeHidden();
  const installs = page.getByRole('switch', { name: 'Update by itself' });
  await expect(installs).toBeDisabled();
  await expect(page.getByText('On this computer you download and install it yourself.').first()).toBeVisible();
  await expect(page.getByRole('listitem').filter({ hasText: 'The history opens faster' })).toBeVisible();

  await expect.poll(async () => (await call(page, 'GET', '/update')).told).toBe(true);
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Take a look' }).click();
  await expect(page.getByRole('region', { name: 'Start and updates' })).toBeFocused();
  await page.reload();
  await expect(settings(page)).toHaveAccessibleName('Settings, version 9.1.0 is available');
  await expect(page.getByRole('button', { name: 'Take a look' })).toBeHidden();
});

test('chooses what to do about new versions, and the start with the system', async ({ page, world }) => {
  const installed = await Installed.on(page);
  await open(page, world, [diverged(world)]);
  await settings(page).click();
  const [looks, installs] = [page.getByRole('switch', { name: 'Look for new versions' }), page.getByRole('switch', { name: 'Update by itself' })];
  const saved = async () => (await call(page, 'GET', '/settings')).updates;
  await expect(looks).toBeChecked();
  await expect(installs).not.toBeChecked();
  await looks.click();
  await expect(page.getByText('Only asks GitHub when you click')).toBeVisible();
  await expect.poll(saved).toBe('never');
  // Nothing can be installed without looking for it.
  await installs.click();
  await expect(looks).toBeChecked();
  await expect.poll(saved).toBe('auto');
  await installs.click();
  await expect(looks).toBeChecked();
  await expect.poll(saved).toBe('ask');
  const start = page.getByLabel('Start when I sign in to the computer');
  await start.click();
  await expect(start).toBeChecked();
  expect(installed.calls).toContain('PUT /autostart');
});

test('installs a new version and comes back with it', async ({ page, world }) => {
  const installed = await Installed.on(page);
  await open(page, world, [diverged(world)]);
  await settings(page).click();
  const install = page.getByRole('button', { name: 'Update and restart' });
  const agree = page.getByRole('alertdialog').or(page.getByRole('dialog', { name: 'Update to 9.1.0?' })).getByRole('button', { name: 'Update and restart' });
  await install.click();
  await expect(page.getByText('Open terminals are closed.')).toBeVisible();
  await agree.click();
  await expect(page.getByRole('progressbar', { name: 'Downloading 9.1.0' })).toBeVisible();
  installed.now.progress = { stage: 'waiting', reasons: ['tasks', 'terminals'] };
  await expect(page.getByText('Tasks of agents')).toBeVisible();
  await expect(page.getByText('Commands running in a terminal')).toBeVisible();
  await page.getByRole('button', { name: 'Cancel update' }).click();
  await expect(install).toBeVisible();
  expect(installed.calls).toContain('DELETE /update/install');

  await install.click();
  await agree.click();
  installed.now.progress = { stage: 'restarting' };
  const cover = page.getByRole('dialog', { name: 'Updating to 9.1.0' });
  await expect(cover).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(cover).toBeVisible();
  installed.gone = true;
  await page.waitForTimeout(1200);
  await expect(cover).toBeVisible();
  // The new one answers. The page belongs to the old one and loads itself again.
  const loaded = page.waitForEvent('load');
  installed.now = { ...installed.now, version: '9.1.0', found: null, progress: null, result: { version: '9.1.0', succeeded: true, seen: false } };
  installed.gone = false;
  await loaded;
  const done = page.getByRole('dialog', { name: 'The update worked!' });
  await expect(done.getByText('Updated to 9.1.0')).toBeVisible();
  // Not in the change log of this build, so it leads to the page of the release.
  await expect(done.getByRole('link', { name: 'What is new' })).toHaveAttribute('href', /releases\/tag\/v9\.1\.0$/);
  // Nobody may have looked at it yet, for example in the tray. Only closing it counts.
  expect(installed.now.result?.seen).toBe(false);
  await page.reload();
  await done.getByRole('button', { name: 'Start' }).click();
  await expect(done).toHaveCount(0);
  await expect(settings(page)).toHaveAccessibleName('Settings');
  await expect.poll(() => installed.now.result?.seen).toBe(true);
});

test('says that an update did not work, and keeps what is typed', async ({ page, world }) => {
  const installed = await Installed.on(page);
  const repo = diverged(world);
  repo.write('new.txt', '1\n');
  await open(page, world, [repo]);
  installed.now.result = { version: '9.1.0', succeeded: false, seen: false };
  await page.reload();
  await expect(page.getByText('Could not update to 9.1.0. The version you had is back')).toBeVisible();

  await settings(page).click();
  installed.now.problem = { code: 'update_not_signed', detail: 'wrong key' };
  await page.getByRole('button', { name: 'Check for updates' }).click();
  await expect(page.getByText('The signature of the new version is wrong.')).toBeVisible();
  await page.keyboard.press('Escape');

  let loads = 0;
  page.on('load', () => (loads += 1));
  // The message for a commit comes back by itself, a question does not.
  await page.getByRole('textbox', { name: 'Commit message' }).fill('feat: half a thought');
  await page.getByRole('button', { name: 'Ask AI' }).click();
  await page.locator('textarea:not([data-kept])').first().fill('Why does');
  installed.now = { ...installed.now, version: '9.1.0', found: null, problem: null };
  await settings(page).click();
  await page.getByRole('button', { name: 'Check for updates' }).click();
  await expect(page.getByText('Updated to 9.1.0. Save what you typed here')).toBeVisible();
  expect(loads).toBe(0);
});

/** Settings whose words lie on, or run into, what they belong to. */
const crowded = (page: Page) =>
  page.locator('.choice, .choice-row').evaluateAll((rows) =>
    rows.filter((row) => {
      const control = row.querySelector('select, input, button, .seg')?.getBoundingClientRect();
      if (!control) return false;
      const words = document.createTreeWalker(row, NodeFilter.SHOW_TEXT);
      const range = document.createRange();
      while (words.nextNode()) {
        if (words.currentNode.parentElement!.closest('select, button, .seg')) continue;
        range.selectNodeContents(words.currentNode);
        for (const word of range.getClientRects()) {
          const apart = word.right <= control.left || word.left >= control.right || word.bottom <= control.top || word.top >= control.bottom;
          if (!apart) return true;
        }
      }
      return false;
    }).map((row) => row.textContent),
  );

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360 },
  { language: 'zh-CN', scheme: 'dark', width: 1360 },
  { language: 'zh-CN', scheme: 'light', width: 768 },
  { language: 'de', scheme: 'dark', width: 390 },
  { language: 'de', scheme: 'light', width: 320 },
] as const;

for (const look of LOOKS) {
  const name = `${look.language}-${look.scheme}-${look.width}`;
  test(`updates look right: ${name}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize({ width: look.width, height: 860 });
    const installed = await Installed.on(page);
    await open(page, world, [diverged(world)]);
    await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), language: look.language });
    await page.reload();
    await showSide(page);
    await check(page, `${ui}-updates-${name}-1-mark`);
    await settings(page).click();
    await page.getByRole('progressbar').or(page.locator('.update-found')).first().scrollIntoViewIfNeeded();
    // What is new lies open. In German it is told in English.
    await expect(page.locator('.update-found').getByRole('listitem').first()).toBeVisible();
    await check(page, `${ui}-updates-${name}-2-found`);
    await expect(page.getByRole('switch', { name: /^(Start when I sign in|开机后|Beim Anmelden)/ })).toBeVisible();
    expect(await crowded(page)).toEqual([]);
    installed.now.progress = { stage: 'downloading', received: 41_300_000, total: 98_000_000 };
    await page.reload();
    await showSide(page);
    await settings(page).click();
    await page.getByRole('progressbar').scrollIntoViewIfNeeded();
    await check(page, `${ui}-updates-${name}-3-loading`);
    installed.now.progress = { stage: 'waiting', reasons: ['git', 'answers', 'tasks', 'terminals'] };
    await expect(page.locator('.update-reasons li')).toHaveCount(4);
    await check(page, `${ui}-updates-${name}-4-waiting`);
    installed.now.progress = { stage: 'restarting' };
    await expect(page.locator('.restart')).toBeVisible();
    await check(page, `${ui}-updates-${name}-5-restarting`);
  });
}
