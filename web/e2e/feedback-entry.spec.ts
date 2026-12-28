import { unlinkSync } from 'node:fs';
import { join } from 'node:path';
import type { Locator, Page } from '@playwright/test';
import { check } from './checks';
import { FEEDBACK_REPOSITORY, signedIn } from './hub';
import { test } from './outside';
import { call, expect, open } from './world';

const EMAIL = 'support@owoblog.com';
const TITLE = 'Cannot open the changes view';
const DETAILS = 'The view stays blank.\n\n<script>This is text, too.</script>';
const REPRODUCE = 'Open a repository.\nClick **Changes** with `git status` visible.';

test.beforeEach(async ({ context }) => {
  await context.route(/^https?:\/\/(?:api\.)?github\.com\//, (route) => route.abort());
});

async function feedback(page: Page) {
  await page.getByRole('button', { name: 'Settings', exact: true }).first().click();
  await page.getByRole('tab', { name: 'Feedback', exact: true }).click();
  return page.getByRole('tabpanel', { name: 'Feedback', exact: true });
}

const titleField = (area: Locator) => area.getByRole('textbox', { name: /^Title/ });
const detailsField = (area: Locator) => area.getByRole('textbox', { name: /^What happened/ });
const reproduceField = (area: Locator) => area.getByRole('textbox', { name: /^How to reproduce/ });
const signIn = (page: Page) => page.getByRole('dialog', { name: 'Sign in to GitHub to send feedback' });

async function fillBug(area: Locator) {
  await area.getByRole('combobox', { name: 'Type', exact: true }).selectOption('bug');
  await titleField(area).fill(TITLE);
  await detailsField(area).fill(DETAILS);
  await reproduceField(area).fill(REPRODUCE);
  await area.getByRole('combobox', { name: /^Impact/ }).selectOption('blocked');
}

async function preview(page: Page, area: Locator) {
  await area.getByRole('button', { name: /^Preview public content/ }).click();
  const dialog = page.getByRole('dialog', { name: 'Public preview' });
  await expect(dialog).toBeVisible();
  return dialog;
}

async function publish(dialog: Locator) {
  await dialog.getByRole('button', { name: 'Publish issue', exact: true }).click();
}

test('publishes the issue exactly as previewed', async ({ page, world, outside }) => {
  signedIn(world);
  await open(page, world, [world.repo('shop')]);
  // The About link reaches the same Feedback page as the settings tab.
  await page.getByRole('button', { name: 'Settings', exact: true }).first().click();
  await page.getByRole('tab', { name: 'About', exact: true }).click();
  await page.getByRole('tabpanel', { name: 'About' }).getByRole('button', { name: 'Feedback', exact: true }).click();
  const area = page.getByRole('tabpanel', { name: 'Feedback', exact: true });
  await expect(area).toContainText('OwOTeam/OwO-Git-Agent');
  await expect(area).toContainText('as ann on GitHub');
  await fillBug(area);
  const type = area.getByRole('combobox', { name: 'Type', exact: true });
  await type.selectOption('feature');
  await expect(titleField(area)).toHaveValue(TITLE);
  await type.selectOption('bug');
  await expect(detailsField(area)).toHaveValue(DETAILS);
  const environment = area.getByRole('checkbox', { name: /^Include version and system/ });
  await expect(environment).toBeChecked();
  const line = await area.getByText(/^\d+\.\d+\.\d+ \(build .+\) · .+ · (glass|classic) · en$/).textContent();
  const dialog = await preview(page, area);
  await expect(dialog).toContainText('OwOTeam/OwO-Git-Agent');
  await expect(dialog).toContainText(/\bann\b/);
  await expect(dialog.getByRole('heading', { name: 'What happened' })).toBeVisible();
  await expect(dialog.locator('strong', { hasText: 'Changes' })).toBeVisible();
  await expect(dialog.getByRole('heading', { name: 'Version and system' })).toBeVisible();
  await expect(dialog.locator('script')).toHaveCount(0);
  await dialog.getByRole('button', { name: 'Markdown body' }).click();
  const title = await dialog.locator('[data-feedback-title]').textContent();
  const body = await dialog.locator('[data-feedback-body]').textContent();
  expect(title).toBe(`[Bug] ${TITLE}`);
  expect(body).toContain(`### What happened\n\n${DETAILS}`);
  expect(body).toContain(`### Steps to reproduce\n\n${REPRODUCE}`);
  expect(body).toContain(line);
  await expect(dialog.locator('[data-feedback-body]')).toHaveCSS('max-height', 'none');
  await dialog.getByRole('button', { name: 'Rendered preview' }).click();
  await expect(dialog.locator('script')).toHaveCount(0);
  expect(outside.hub.feedback).toEqual([]);
  await publish(dialog);
  await expect(page.getByText('Submitted', { exact: true })).toBeVisible();
  await expect(area.getByRole('link', { name: 'View on GitHub' })).toHaveAttribute('href', `${FEEDBACK_REPOSITORY}/issues/1`);
  expect(outside.hub.feedback).toEqual([{ title, body, labels: ['bug'] }]);
  await expect(titleField(area)).toHaveValue('');
  await expect(detailsField(area)).toHaveValue('');
});

test('keeps the draft when GitHub refuses the issue', async ({ page, world, outside }) => {
  signedIn(world);
  outside.hub.feedbackReply = { status: 403, body: { message: 'Forbidden' } };
  await open(page, world, [world.repo('shop')]);
  const area = await feedback(page);
  await fillBug(area);
  const dialog = await preview(page, area);
  await publish(dialog);
  await expect(area.getByRole('alert')).toContainText(/permission/i);
  await expect(dialog).toHaveCount(0);
  await expect(titleField(area)).toHaveValue(TITLE);
  await expect(detailsField(area)).toHaveValue(DETAILS);
  await expect(reproduceField(area)).toHaveValue(REPRODUCE);
  expect(outside.hub.feedback).toHaveLength(1);
});

test('shows how to check for an issue when receipt is uncertain', async ({ page, world, outside }) => {
  signedIn(world);
  await open(page, world, [world.repo('shop')]);
  const area = await feedback(page);
  await fillBug(area);
  let submissions = 0;
  await page.route('**/api/v1/feedback', async (route) => {
    if (route.request().method() !== 'POST') return route.fallback();
    submissions += 1;
    await route.fetch({ maxRedirects: 0 });
    await route.abort('connectionreset');
  });
  await publish(await preview(page, area));
  await expect(area.getByRole('alert')).toContainText(/may have been submitted/i);
  await expect(area.getByRole('link', { name: /view issues|check issues/i })).toHaveAttribute('href', `${FEEDBACK_REPOSITORY}/issues`);
  expect(submissions).toBe(1);
  expect(outside.hub.feedback).toHaveLength(1);
});

test('offers GitHub sign-in and a copyable email when signed out', async ({ page, world, outside }) => {
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  await open(page, world, [world.repo('shop')]);
  const area = await feedback(page);
  await expect(area.getByRole('button', { name: 'Go to sign-in' })).toBeVisible();
  await expect(signIn(page)).toHaveCount(0);
  await area.getByRole('button', { name: 'Preview public content' }).click();
  const dialog = signIn(page);
  await expect(dialog.getByRole('link', { name: EMAIL })).toHaveAttribute('href', `mailto:${EMAIL}`);
  await dialog.getByRole('button', { name: 'Copy email' }).click();
  await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe(EMAIL);
  await dialog.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(area.getByRole('link', { name: EMAIL })).toHaveAttribute('href', `mailto:${EMAIL}`);
  await area.getByRole('button', { name: 'Go to sign-in' }).click();
  await expect(page.getByRole('tab', { name: 'Signing' })).toHaveAttribute('aria-selected', 'true');
  const github = page.locator('[data-github-signing]');
  const logIn = github.getByRole('button', { name: 'Sign in to GitHub', exact: true });
  await expect(logIn).toBeInViewport();
  await logIn.click();
  await expect(github.getByText('AB12-CD34')).toBeVisible();
  // The local replacement for gh completes without opening the real GitHub page.
  signedIn(world);
  await expect(github.getByText('Signed in as ann')).toBeVisible();
  await page.getByRole('tab', { name: 'Feedback', exact: true }).click();
  await expect(titleField(area)).toBeVisible();
  expect(outside.hub.feedback).toEqual([]);
});

test('offers sign-in again and keeps the draft after credentials expire', async ({ page, world, outside }) => {
  signedIn(world);
  await open(page, world, [world.repo('shop')]);
  const area = await feedback(page);
  await fillBug(area);
  await area.getByRole('checkbox', { name: /^Include version and system/ }).uncheck();
  const dialog = await preview(page, area);
  await expect(dialog).not.toContainText('Version and system');
  await dialog.getByRole('button', { name: 'Markdown body' }).click();
  await expect(dialog.locator('[data-feedback-body]')).not.toContainText('Version and system');
  unlinkSync(join(world.folder, 'signed-in'));
  await publish(dialog);
  const expired = signIn(page);
  await expect(expired).toBeVisible();
  await expired.getByRole('button', { name: 'Go to sign-in' }).click();
  signedIn(world);
  await page.getByRole('tab', { name: 'Feedback', exact: true }).click();
  await expect(titleField(area)).toHaveValue(TITLE);
  await expect(detailsField(area)).toHaveValue(DETAILS);
  await expect(reproduceField(area)).toHaveValue(REPRODUCE);
  expect(outside.hub.feedback).toEqual([]);
});

const LANGUAGES = [
  ['en', 'Settings', 'Feedback'],
  ['zh-CN', '设置', '反馈'],
  ['de', 'Einstellungen', 'Feedback'],
] as const;

for (const [language, settingsName, feedbackName] of LANGUAGES) {
  for (const theme of ['light', 'dark'] as const) {
    test(`feedback fits at 860px in ${language} with the ${theme} theme`, async ({ page, world, ui, outside: _ }) => {
      signedIn(world);
      await open(page, world, [world.repo('shop')]);
      const settings = await call(page, 'GET', '/settings');
      await call(page, 'PUT', '/settings', { ...settings, language, theme });
      await page.reload();
      await page.getByRole('button', { name: settingsName, exact: true }).first().click();
      await page.getByRole('tab', { name: feedbackName, exact: true }).click();
      await page.setViewportSize({ width: 860, height: 900 });
      await expect(page.locator('html')).toHaveAttribute('data-theme', theme);
      await expect(page.getByRole('tabpanel', { name: feedbackName }).getByRole('textbox').first()).toBeVisible();
      await check(page, `${ui}-feedback-entry-${language}-${theme}-860`);
    });
  }
}

test('tabs stay in view, each page starts at the top, and motion is shared', async ({ page, world, outside: _ }) => {
  signedIn(world);
  await open(page, world, [world.repo('shop')]);
  const area = await feedback(page);
  await page.setViewportSize({ width: 860, height: 640 });
  await fillBug(area);
  const action = area.getByRole('button', { name: 'Preview public content' });
  const fields = area.locator('.feedback-fields');
  await fields.evaluate((node) => { node.scrollTop = 0; });
  await expect(action).toBeInViewport({ ratio: 1 });
  const top = (await action.boundingBox())!.y;
  await fields.evaluate((node) => { node.scrollTop = node.scrollHeight; });
  await expect.poll(() => fields.evaluate((node) => node.scrollTop)).toBeGreaterThan(0);
  expect((await action.boundingBox())!.y).toBe(top);
  await expect(area.getByRole('checkbox', { name: /^Include version/ })).toBeInViewport();
  await expect(page.getByRole('tab', { name: 'Feedback', exact: true })).toBeInViewport();
  await page.getByRole('tab', { name: 'General', exact: true }).click();
  const general = page.getByRole('tabpanel', { name: 'General' });
  await expect.poll(() => general.evaluate((node) =>
    (node.classList.contains('settings') ? node : node.parentElement!).scrollTop)).toBe(0);
  await expect(general.getByRole('switch', { name: 'Show pictures from the internet' })).toBeVisible();
  await general.getByRole('group', { name: 'Motion' }).getByRole('button', { name: 'Off', exact: true }).click();
  await expect(page.locator('html')).toHaveAttribute('data-motion', 'off');
  await expect.poll(async () => (await call(page, 'GET', '/settings')).motion).toBe('off');
});
