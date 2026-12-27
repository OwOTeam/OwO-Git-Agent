import type { Page } from '@playwright/test';
import { check } from './checks';
import { call, expect, holdSaving, open, test, type Repo } from './world';

function sources(repo: Repo) {
  repo.write('src/main/app.ts', 'export const one = 1;\nexport const two = "zwei"; // a comment\n');
  repo.write('src/main/style.css', 'a { color: red; }\n');
  repo.write('docs/guide.md', '# Guide\n\nText\n');
  repo.write('Cargo.toml', '[package]\nname = "x"\n');
  repo.write('data.bin', 'a\u0000b');
  repo.write('.gitignore', 'dist/\n');
  repo.commit('first');
  repo.write('dist/out.js', 'x');
  repo.write('src/main/app.ts', 'export const one = 1;\nexport const two = "deux"; // a comment\n');
  repo.write('src/new.rs', 'fn main() {}\n');
}

const tree = (page: Page) => page.getByRole('tree');
const row = (page: Page, name: string) => tree(page).getByRole('treeitem', { name });

test('shows the files of the project with their pictures and marks', async ({ page, world }) => {
  const repo = world.repo('shop');
  sources(repo);
  const other = world.repo('other');
  other.write('only-here.txt', 'x\n');
  other.commit('first');
  await open(page, world, [repo, other]);
  await expect(tree(page).getByRole('treeitem')).toHaveText([/^docs/, /^src/, /^\.gitignore/, /^Cargo\.toml/, /^data\.bin/]);
  await expect(row(page, 'src').getByRole('img', { name: 'contains changes' })).toBeVisible();
  await row(page, 'src').click();
  await expect(row(page, 'new.rs')).toContainText('U');
  await expect(row(page, 'new.rs').locator('img')).toHaveAttribute('src', /rust/);
  // With the keyboard, as in any tree.
  await row(page, 'src').focus();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowRight');
  await expect(row(page, 'app.ts')).toContainText('M');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('textbox', { name: 'Content of src/main/app.ts' })).toContainText('deux');
  await expect(page.getByRole('tab', { name: 'File' })).toHaveAttribute('aria-selected', 'true');
  await expect(row(page, 'app.ts')).toHaveAttribute('aria-selected', 'true');

  await page.getByRole('searchbox', { name: 'Find a file' }).fill('main css');
  await expect(tree(page).getByRole('treeitem')).toHaveCount(1);
  await row(page, 'style.css').click();
  await expect(page.getByRole('textbox', { name: 'Content of src/main/style.css' })).toBeVisible();

  // Another project brings its own files.
  await page.getByRole('button', { name: /^other/ }).first().click();
  await expect(row(page, 'only-here.txt')).toBeVisible();
});

test('files and folders have a menu of their own', async ({ page, world }) => {
  const repo = world.repo('shop');
  sources(repo);
  await open(page, world, [repo]);
  const item = (name: string | RegExp) => page.getByRole('menuitem', { name });
  await row(page, 'src').click({ button: 'right' });
  await expect(page.getByRole('menu')).toContainText('Copy path');
  await expect(item('Open')).toHaveCount(0);
  await page.keyboard.press('Escape');

  await row(page, 'Cargo.toml').click({ button: 'right' });
  await item('Open').click();
  await expect(page.getByRole('textbox', { name: 'Content of Cargo.toml' })).toBeVisible();
  await row(page, 'Cargo.toml').click({ button: 'right' });
  await item('History of this file').click();
  await expect(page.locator('dialog[open]')).toContainText('first');
  await page.keyboard.press('Escape');

  // A file Git does not know yet has no history.
  await row(page, 'src').click();
  await row(page, 'new.rs').click({ button: 'right' });
  await expect(item('History of this file')).toBeDisabled();
});

test('edits a file only when asked to, and saves it', async ({ page, world }) => {
  const errors: string[] = [];
  page.on('console', (message) => message.type() === 'error' && errors.push(message.text()));
  const repo = world.repo('shop');
  sources(repo);
  await open(page, world, [repo]);
  await row(page, 'Cargo.toml').click();
  const shown = page.getByRole('textbox', { name: 'Content of Cargo.toml' });
  await shown.click();
  await page.keyboard.type('typed by accident');
  await expect(shown).not.toContainText('accident');
  // Colours arrive although the page forbids styles made by scripts.
  await expect(page.locator('.code-editor .cm-line span').first()).not.toHaveCSS('color', await shown.evaluate((box) => getComputedStyle(box).color));

  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await expect(page.getByRole('textbox', { name: 'Edit Cargo.toml' })).toBeFocused();
  await page.keyboard.press('Control+End');
  await page.keyboard.insertText('version = "1"\n');
  await expect(page.getByText('Not saved')).toBeVisible();
  await page.keyboard.press('Control+s');
  await expect(page.getByText('Saved', { exact: true })).toBeVisible();
  expect(repo.read('Cargo.toml')).toBe('[package]\nname = "x"\nversion = "1"\n');
  await expect(row(page, 'Cargo.toml')).toContainText('M', { timeout: 12_000 });
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(shown).not.toContainText('version');
  expect(repo.read('Cargo.toml')).toBe('[package]\nname = "x"\n');

  // Pages are shown as pages, and what is no text is not shown as such.
  await row(page, 'docs').click();
  await row(page, 'guide.md').click();
  await expect(page.locator('main').getByText('Guide', { exact: true })).toBeVisible();
  await row(page, 'data.bin').click();
  await expect(page.getByText('This file is not text')).toBeVisible();
  await page.getByRole('button', { name: 'Close data.bin' }).click();
  await expect(page.getByRole('tab', { name: 'File' })).toHaveCount(0);
  expect(errors).toEqual([]);
});

test('what is typed while a file is being saved is kept', async ({ page, world }) => {
  const repo = world.repo('shop');
  sources(repo);
  await open(page, world, [repo]);
  await row(page, 'Cargo.toml').click();
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  const editor = page.getByRole('textbox', { name: 'Edit Cargo.toml' });
  await expect(editor).toBeFocused();
  await page.keyboard.press('Control+End');
  await page.keyboard.insertText('one\n');

  const letOn = await holdSaving(page);
  await page.keyboard.press('Control+s');
  await letOn.asked;
  await page.keyboard.insertText('two\n');
  letOn.now();
  await expect(page.getByText('Saved', { exact: true })).toBeVisible();
  expect(repo.read('Cargo.toml')).toBe('[package]\nname = "x"\none\n');
  await expect(editor).toContainText('two');
  await expect(page.getByText('Not saved')).toBeVisible();
  await page.keyboard.press('Control+s');
  await expect(page.getByText('Not saved')).toHaveCount(0);
  expect(repo.read('Cargo.toml')).toBe('[package]\nname = "x"\none\ntwo\n');
});

test('saving waits until the version of somebody else is read', async ({ page, world }) => {
  const repo = world.repo('shop');
  sources(repo);
  await open(page, world, [repo]);
  await row(page, 'Cargo.toml').click();
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await expect(page.getByRole('textbox', { name: 'Edit Cargo.toml' })).toBeFocused();
  await page.keyboard.press('Control+End');
  await page.keyboard.insertText('mine\n');
  repo.write('Cargo.toml', 'theirs\n');
  await page.keyboard.press('Control+s');
  await expect(page.getByText('Another program changed this file')).toBeVisible();
  // A slow disk, or a busy computer.
  await page.route('**/content?*', async (route) => {
    await new Promise((done) => setTimeout(done, 700));
    await route.continue();
  });
  await page.getByRole('button', { name: 'Keep my text and replace theirs on saving' }).click();
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(page.getByText('Saved', { exact: true })).toBeVisible();
  await expect(page.getByText('Another program changed this file')).toHaveCount(0);
  expect(repo.read('Cargo.toml')).toBe('[package]\nname = "x"\nmine\n');
});

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360 },
  { language: 'de', scheme: 'dark', width: 1180 },
  { language: 'zh-CN', scheme: 'dark', width: 1360 },
  { language: 'zh-CN', scheme: 'light', width: 390 },
] as const;

for (const { language, scheme, width } of LOOKS) {
  test(`files look right: ${language}, ${scheme}, ${width}px`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const repo = world.repo('shop');
    sources(repo);
    await open(page, world, [repo]);
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language });
    await page.setViewportSize({ width, height: 860 });
    await page.reload();
    const name = `${ui}-files-${language}-${scheme}-${width}`;
    if (width < 860) await page.locator(ui === 'glass' ? '.side-toggle' : '.topbar .only-narrow').click();
    await row(page, 'src').click();
    await row(page, 'main').click();
    await check(page, `${name}-1-tree`);
    await row(page, 'app.ts').click();
    await expect(page.locator('.code-editor .cm-line').first()).toBeVisible();
    await check(page, `${name}-2-file`);
    await page.locator('.file-page__do button').first().click();
    await check(page, `${name}-3-edit`);
    if (width < 650) {
      await page.locator('.more-views > button').click();
      await check(page, `${name}-4-more`);
    }
  });
}
