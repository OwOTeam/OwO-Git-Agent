import { existsSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { test } from './outside';
import { expect, open, speak, type World } from './world';

const TOKENS = 'https://github.com/settings/tokens/new?scopes=repo,workflow';

/** The program runs there. What the browser says about its own computer does not count. */
const onSystem = (page: Page, system: string) =>
  page.route('**/api/v1/github', async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), system } });
  });

/** As long as this is not called, the tool of GitHub is not on the computer. */
function withoutTool(world: World) {
  const [tool, away] = [join(world.folder, 'gh'), join(world.folder, 'gh-later')];
  renameSync(tool, away);
  return { install: () => renameSync(away, tool) };
}

const openSigning = async (page: Page) => {
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByRole('tab', { name: 'Signing' }).click();
};

for (const [platform, system, command] of [
  ['Windows', 'windows', 'winget install --id GitHub.cli -e'],
  ['macOS', 'macos', 'brew install gh'],
] as const) {
  test(`says how to get the tool of GitHub on ${platform}`, async ({ page, world, outside: _, ui }) => {
    withoutTool(world);
    await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
    await onSystem(page, system);
    await open(page, world, [world.repo('shop')]);
    await openSigning(page);
    await expect(page.getByText(command, { exact: true })).toBeVisible();
    await page.getByRole('button', { name: 'Copy command' }).click();
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(command);
    await expect(page.getByRole('link', { name: 'More on cli.github.com' })).toHaveAttribute('href', 'https://cli.github.com');
    await expect(page.getByRole('link', { name: 'Guide for Linux' })).toHaveCount(0);
    await page.getByText('Use a token instead').click();
    await check(page, `${ui}-github-tool-${platform}`);
  });
}

test('finds the tool of GitHub as soon as it is there', async ({ page, world, outside: _ }) => {
  const tool = withoutTool(world);
  await onSystem(page, 'linux');
  // The page is open on another computer.
  await page.addInitScript(() => {
    Object.defineProperty(Navigator.prototype, 'userAgentData', { get: () => ({ platform: 'macOS' }) });
  });
  await open(page, world, [world.repo('shop')]);
  await openSigning(page);
  const guide = page.getByRole('link', { name: 'Guide for Linux' });
  await expect(guide).toHaveAttribute('href', 'https://github.com/cli/cli/blob/trunk/docs/install_linux.md');
  await expect(page.getByRole('button', { name: 'Copy command' })).toHaveCount(0);
  const again = page.getByRole('button', { name: 'Look again' });
  await again.click();
  await expect(page.getByText('The tool of GitHub was not found this time either')).toBeVisible();
  // The program only looks. It never installs anything.
  expect(existsSync(join(world.folder, 'gh'))).toBe(false);
  tool.install();
  await again.click();
  await expect(page.getByText('Found. You can sign in now')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Sign in to GitHub' })).toBeVisible();
  await expect(again).toHaveCount(0);
});

test('signs out of GitHub again, and says first who else is signed out', async ({ page, world, outside: _, ui }) => {
  writeFileSync(join(world.folder, 'signed-in'), '');
  await open(page, world, [world.repo('shop')]);
  await openSigning(page);
  const out = page.getByRole('button', { name: 'Sign out', exact: true });
  await out.click();
  const question = page.getByRole('dialog', { name: /^Sign out .+\?$/ });
  await expect(question).toContainText('gh in the terminal');
  await check(page, `${ui}-github-sign-out`);
  await question.getByRole('button', { name: 'Cancel' }).click();
  await expect(page.getByText(/^Signed in as/)).toBeVisible();
  await out.click();
  await question.getByRole('button', { name: 'Sign out' }).click();
  await expect(page.getByText('Signed out on this computer.')).toBeVisible();
  await expect(page.getByRole('link', { name: 'Open the page with permissions' })).toHaveAttribute('href', 'https://github.com/settings/applications');
  await expect(page.getByRole('button', { name: 'Sign in to GitHub' })).toBeVisible();
  await expect(out).toHaveCount(0);
  expect(existsSync(join(world.folder, 'signed-in'))).toBe(false);
  await check(page, `${ui}-github-signed-out`);
});

test('leads to a new token in three steps', async ({ page, world, outside: _ }) => {
  await open(page, world, [world.repo('shop')]);
  await openSigning(page);
  await page.getByText('Use a token instead').click();
  const steps = page.locator('.setup-steps > li');
  await expect(steps).toHaveCount(3);
  await expect(steps.first().getByRole('link')).toHaveAttribute('href', TOKENS);
  await expect(steps.first()).toContainText('Needed: repo, workflow.');
  await expect(steps.first()).toContainText('Tick write:gpg_key only if');
  await steps.last().getByLabel('Paste the token here').fill('token');
  await steps.last().getByRole('button', { name: 'Save' }).click();
  await expect(page.getByText(/^Signed in as/)).toBeVisible();
});

for (const look of [
  { name: 'phone', width: 320, height: 640, scheme: 'dark', language: 'de', token: 'Stattdessen ein Token verwenden' },
  { name: 'half', width: 860, height: 900, scheme: 'dark', language: 'zh-CN', token: '改用令牌' },
] as const) {
  test(`the way to GitHub fits on a ${look.name} screen`, async ({ page, world, outside: _, ui }) => {
    withoutTool(world);
    await onSystem(page, 'windows');
    await page.emulateMedia({ colorScheme: look.scheme });
    await open(page, world, [world.repo('shop')]);
    await speak(page, look.language);
    await page.keyboard.press('Control+,');
    await page.getByRole('dialog').getByRole('tab').nth(3).click();
    await page.setViewportSize(look);
    const more = page.locator('details').filter({ hasText: look.token }).locator('summary');
    await more.click();
    await more.scrollIntoViewIfNeeded();
    await check(page, `${ui}-github-${look.name}`);
  });
}
