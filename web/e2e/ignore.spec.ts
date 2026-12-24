import { existsSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { call, expect, open, test, type World } from './world';

function shop(world: World) {
  const repo = world.repo('shop');
  repo.write('debug.log', '1\n');
  repo.write('server.ts', 'export {};\n');
  repo.commit('feat: start');
  repo.write('.gitignore', '# built\ndist/\n*.log\n.env\n');
  repo.write('web/.gitignore', 'cache/\n');
  repo.commit('chore: rules');
  repo.write('dist/deep/out.js', 'x\n');
  repo.write('.env', 'A=1\n');
  repo.write('web/cache/one.bin', 'x\n');
  repo.write('web/notes.tmp', 'x\n');
  repo.write('other.tmp', 'x\n');
  return repo;
}

const row = (page: Page, name: string | RegExp) => page.getByRole('tree').getByRole('treeitem', { name });
const dialog = (page: Page) => page.getByRole('dialog').last();
const item = (page: Page, name: string) => page.getByRole('menuitem', { name });
const status = (repo: { git: (...words: string[]) => string }) => repo.git('status', '--porcelain').trim();

async function openRules(page: Page) {
  await page.getByRole('button', { name: /^shop/ }).first().click({ button: 'right' });
  await item(page, 'Rules for ignored files').click();
  await expect(dialog(page).getByRole('list', { name: 'Rules for ignored files' })).toBeVisible();
}

test('the tree shows ignored files on request and says why', async ({ page, world, ui }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  await expect(row(page, 'server.ts')).toBeVisible();
  await expect(row(page, /^\.env/)).toHaveCount(0);
  await page.getByRole('button', { name: 'Show ignored files' }).click();
  await expect(row(page, /^\.env/)).toContainText('I');
  // What is in an ignored folder is read when it is opened.
  await row(page, /^dist/).click();
  await row(page, /^deep/).click();
  await expect(row(page, /^out\.js/)).toBeVisible();
  await check(page, `ignored-tree-${ui}`);

  await row(page, /^\.env/).click();
  await expect(page.getByText('Ignored by the rule .env in .gitignore, line 4.')).toBeVisible();
  await row(page, /^dist/).click({ button: 'right' });
  await item(page, 'Why is this ignored?').click();
  await expect(dialog(page)).toContainText('Ignored by the rule dist/ in .gitignore, line 2.');
  await dialog(page).getByRole('button', { name: 'Show the rules' }).click();
  await expect(dialog(page)).toContainText('Rules for ignored files');
  await page.keyboard.press('Escape');

  // The choice is kept.
  await page.reload();
  await expect(row(page, /^\.env/)).toBeVisible();
  await page.getByRole('button', { name: 'Hide ignored files' }).click();
  await expect(row(page, /^\.env/)).toHaveCount(0);
});

test('rules are tried out before they are saved', async ({ page, world, ui }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  await openRules(page);
  const files = dialog(page).getByRole('list', { name: 'Rules for ignored files' });
  await expect(files.getByRole('button')).toHaveText([/\.gitignore3 rules/, /web\/\.gitignore1 rule/, /Only on this computer/, /All of your projects/]);
  await check(page, `ignore-rules-${ui}`);
  await files.getByRole('button', { name: /All of your projects/ }).click();
  await expect(dialog(page).getByRole('button', { name: 'Edit' })).toHaveCount(0);

  await files.getByRole('button', { name: /^\.gitignore/ }).click();
  await dialog(page).getByRole('button', { name: 'Edit' }).click();
  const text = dialog(page).getByRole('textbox', { name: 'Edit .gitignore' });
  await text.click();
  await page.keyboard.press('ControlOrMeta+a');
  await page.keyboard.type('dist/\n*.log\n*.tmp');
  const before = repo.read('.gitignore');
  await dialog(page).getByRole('button', { name: 'Save' }).click();
  const question = page.getByRole('dialog', { name: 'Save these rules?' });
  await expect(question.getByRole('list', { name: '2 files will be ignored' })).toHaveText(/other\.tmp.*web\/notes\.tmp/);
  await expect(question.getByRole('list', { name: '1 file is no longer ignored and shows up as new' })).toHaveText('.env');
  await check(page, `ignore-trial-${ui}`);
  await question.getByRole('button', { name: 'Cancel' }).click();
  expect(repo.read('.gitignore')).toBe(before);

  await dialog(page).getByRole('button', { name: 'Save' }).click();
  await question.getByRole('button', { name: 'Save' }).click();
  await expect.poll(() => status(repo)).toBe('M .gitignore\n?? .env');
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect.poll(() => repo.read('.gitignore')).toBe(before);
});

test('files that Git knows already can be let go', async ({ page, world }) => {
  const repo = shop(world);
  const before = status(repo);
  await open(page, world, [repo]);
  await openRules(page);
  await expect(dialog(page)).toContainText('Files the rules do not reach');
  await dialog(page).getByRole('button', { name: 'Stop tracking debug.log' }).click();
  const question = page.getByRole('dialog', { name: 'Stop tracking these files?' });
  await expect(question).toContainText('others lose their copies when they pull');
  await expect(question.getByRole('button', { name: 'Cancel' })).toBeFocused();
  expect(status(repo)).toBe(before);
  await question.getByRole('button', { name: 'Stop tracking' }).click();
  await expect.poll(() => status(repo)).toContain('D  debug.log');
  expect(existsSync(join(repo.path, 'debug.log'))).toBe(true);
  await expect(dialog(page).getByText('Files the rules do not reach')).toHaveCount(0);
});

test('a new file can be ignored alone, with its kind or with its folder', async ({ page, world, ui }) => {
  const repo = shop(world);
  await open(page, world, [repo]);
  await row(page, 'web').click();
  await row(page, 'notes.tmp').click({ button: 'right' });
  await item(page, 'Ignore from now on').click();
  const effect = dialog(page).getByRole('list', { name: /will be ignored/ });
  await expect(effect).toHaveText('web/notes.tmp');
  await dialog(page).getByRole('radio', { name: /All files of this kind/ }).check();
  await expect(effect).toHaveText(/other\.tmp.*web\/notes\.tmp/);
  await check(page, `ignore-file-${ui}`);
  await dialog(page).getByRole('combobox', { name: 'Where the rule goes' }).selectOption({ label: 'web/.gitignore' });
  await expect(effect).toHaveText('web/notes.tmp');
  await dialog(page).getByRole('button', { name: 'Ignore', exact: true }).click();
  await expect.poll(() => repo.read('web/.gitignore')).toBe('cache/\n*.tmp\n');
  await expect(row(page, 'notes.tmp')).toHaveCount(0);
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect.poll(() => repo.read('web/.gitignore')).toBe('cache/\n');
});

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360 },
  { language: 'de', scheme: 'dark', width: 860 },
  { language: 'zh-CN', scheme: 'dark', width: 1360 },
  { language: 'zh-CN', scheme: 'light', width: 390 },
  { language: 'de', scheme: 'light', width: 320 },
] as const;

for (const { language, scheme, width } of LOOKS) {
  test(`ignored files look right: ${language}, ${scheme}, ${width}px`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const repo = shop(world);
    repo.write('web/a-very-long-folder-name/with-another-long-one/temporary-output-of-the-build.tmp', 'x\n');
    await open(page, world, [repo]);
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language });
    await page.setViewportSize({ width, height: 860 });
    await page.reload();
    const name = `${ui}-ignore-${language}-${scheme}-${width}`;
    const menu = async (icon: string) => page.getByRole('menuitem').filter({ has: page.locator(`.lucide-${icon}`) }).click();
    if (width <= 860) await page.locator(ui === 'glass' ? '.side-toggle' : '.topbar .only-narrow').click();
    await page.locator('.files-tree__find button').first().click();
    await expect(row(page, /^\.env/)).toBeVisible();
    await check(page, `${name}-1-tree`);
    await row(page, 'other.tmp').click({ button: 'right' });
    await menu('eye-off');
    await dialog(page).getByRole('radio').nth(1).check();
    await expect(dialog(page).locator('.effects li')).toHaveCount(3);
    await check(page, `${name}-2-new-rule`);
    await page.keyboard.press('Escape');

    await page.getByRole('button', { name: /^shop/ }).first().click({ button: 'right' });
    await menu('eye-off');
    const editor = dialog(page).locator('.code-editor');
    await expect(editor.locator('.cm-line').first()).toBeVisible();
    await check(page, `${name}-3-rules`);
    await dialog(page).locator('.rules__head button').click();
    await editor.getByRole('textbox').click();
    await page.keyboard.press('ControlOrMeta+a');
    await page.keyboard.type('*.log\n*.tmp');
    await dialog(page).locator('.rules__head button').first().click();
    await expect(dialog(page).locator('.effects > section')).toHaveCount(2);
    await check(page, `${name}-4-question`);
    await page.locator('dialog[open]').last().locator('button[type=submit]').click();
    // It can be used although a window is open.
    await expect(page.locator('dialog[open] .on-top button').first()).toBeVisible();
    await check(page, `${name}-5-saved`);
  });
}
