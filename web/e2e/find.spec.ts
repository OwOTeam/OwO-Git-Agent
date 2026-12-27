import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { check } from './checks';
import { png } from './samples';
import { expect, open, speak, test } from './world';

test('opens the editor search panel without focusing the code, with no replace when read-only', async ({ page, world }) => {
  const repo = world.repo('code');
  repo.write('app.ts', 'export const foo = 1;\nexport const bar = foo + 2;\n');
  repo.commit('init');
  await open(page, world, [repo]);

  const item = page.getByRole('tree').getByRole('treeitem', { name: 'app.ts' });
  await item.click();
  await expect(page.getByRole('textbox', { name: 'Content of app.ts' })).toBeVisible();
  // Focus stays on the file tree, not inside CodeMirror.
  await page.keyboard.press('Control+f');

  const panel = page.locator('.code-editor .cm-search');
  await expect(panel).toBeVisible();
  await expect(panel.locator('input[name="search"]')).toBeFocused();
  await expect(panel.locator('input[name="replace"]')).toHaveCount(0);
  await expect(panel.locator('button[name="replace"]')).toHaveCount(0);
  await expect(panel.locator('button[name="replaceAll"]')).toHaveCount(0);
});

test('finds text in Markdown previews, diffs across spans, images, dialogs, and keeps board Ctrl+F', async ({
  page,
  world,
  ui,
}) => {
  const repo = world.repo('docs');
  repo.write('guide.md', '# Guide\n\nAlpha needle one.\n\nMiddle needle two.\n\nLast Needle three.\n');
  repo.write('other.md', '# Other\n\nOnly one needle here.\n');
  repo.write('code.ts', 'export const foo = 1;\nexport const bar = 2;\n');
  repo.write('TODO.md', '- [ ] First card\n');
  writeFileSync(join(repo.path, 'pic.png'), png(60, 40, [40, 120, 220]));
  repo.commit('init');
  repo.write('code.ts', 'export const foo = 10;\nexport const bar = 2;\nexport const baz = foo;\n');
  await open(page, world, [repo]);

  // Diff view: phrase spanning syntax highlight spans ("const foo"), plus magnifying glass button.
  await page.getByRole('button', { name: 'code.ts' }).first().click();
  await page.getByRole('button', { name: 'Find in file (Ctrl+F)' }).click();
  const bar = page.getByRole('search', { name: 'Find' });
  const input = bar.getByRole('searchbox', { name: 'Find text' });
  await expect(input).toBeFocused();
  await input.fill('const foo');
  await expect(bar).toContainText('1 of 2');
  await page.keyboard.press('Enter');
  await expect(bar).toContainText('2 of 2');
  await page.keyboard.press('Shift+Enter');
  await expect(bar).toContainText('1 of 2');
  await check(page, `${ui}-find-diff-1360`);
  await page.keyboard.press('Escape');
  await expect(bar).toBeHidden();
  await expect(page.getByRole('button', { name: 'Find in file (Ctrl+F)' })).toBeFocused();

  // Markdown preview: highlights, case toggle, wrap-around, and keeping bar/query across files.
  const tree = page.getByRole('tree');
  await tree.getByRole('treeitem', { name: 'guide.md' }).click();
  await expect(page.getByRole('heading', { name: 'Guide', exact: true })).toBeVisible();
  await page.keyboard.press('Control+f');
  await expect(input).toBeFocused();
  await input.fill('needle');
  await expect(bar).toContainText('1 of 3');
  // Every Ctrl+F comes back to the field, not only the first two.
  for (let again = 0; again < 3; again++) {
    await page.getByRole('heading', { name: 'Guide', exact: true }).click();
    await expect(input).not.toBeFocused();
    await page.keyboard.press('Control+f');
    await expect(input).toBeFocused();
  }
  const highlights = await page.evaluate(() => {
    const css = globalThis.CSS as typeof CSS & { highlights?: Map<string, { size: number }> };
    return { all: css.highlights?.get('owo-find')?.size ?? 0, current: css.highlights?.get('owo-find-current')?.size ?? 0 };
  });
  expect(highlights.all).toBe(3);
  expect(highlights.current).toBe(1);

  await bar.getByRole('button', { name: 'Match case' }).click();
  await expect(bar).toContainText('1 of 2');
  await page.keyboard.press('F3');
  await expect(bar).toContainText('2 of 2');
  await page.keyboard.press('F3');
  await expect(bar).toContainText('1 of 2');
  await page.keyboard.press('Shift+F3');
  await expect(bar).toContainText('2 of 2');

  // Switching files keeps the find bar open and re-searches with the same query.
  await tree.getByRole('treeitem', { name: 'other.md' }).click();
  await expect(page.getByRole('heading', { name: 'Other', exact: true })).toBeVisible();
  await expect(bar).toBeVisible();
  await expect(input).toHaveValue('needle');
  await expect(bar).toContainText('1 of 1');

  await input.fill('not-present-anywhere');
  await expect(bar).toContainText('Not found');
  await page.keyboard.press('Escape');
  await expect(bar).toBeHidden();

  // Image file shows an info message instead of opening an empty find bar.
  await tree.getByRole('treeitem', { name: 'pic.png' }).click();
  await expect(page.getByRole('img', { name: /pic\.png/ })).toBeVisible();
  await page.keyboard.press('Control+f');
  await expect(page.getByText('There is no text to search here')).toBeVisible();
  await expect(bar).toBeHidden();

  // Dialog with FileStory: Escape closes only the find bar, leaving the dialog open.
  await tree.getByRole('treeitem', { name: 'code.ts' }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'History of this file' }).click();
  const dialog = page.locator('dialog[open]');
  await expect(dialog.getByRole('cell', { name: /export const foo/ }).first()).toBeVisible();
  await page.keyboard.press('Control+f');
  const dialogBar = dialog.getByRole('search', { name: 'Find' });
  await expect(dialogBar).toBeVisible();
  await dialogBar.getByRole('searchbox', { name: 'Find text' }).fill('export');
  await expect(dialogBar).toContainText(/1 of \d+/);
  await page.keyboard.press('Escape');
  await expect(dialogBar).toBeHidden();
  await expect(dialog).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();

  // Board Ctrl+F still focuses the card search input.
  await page.getByRole('tab', { name: 'Board' }).click();
  const cards = page.getByRole('combobox', { name: 'Find cards' });
  await expect(cards).toBeVisible();
  await page.keyboard.press('Control+f');
  await expect(cards).toBeFocused();
});

test('fits cleanly at 860px and in German', async ({ page, world, ui }) => {
  const repo = world.repo('de-find');
  repo.write('app.ts', 'export const wert = 1;\n');
  repo.commit('init');
  repo.write('app.ts', 'export const wert = 2;\nexport const noch = wert;\n');
  await open(page, world, [repo]);
  await speak(page, 'de');
  await page.setViewportSize({ width: 860, height: 700 });
  await page.getByRole('button', { name: 'app.ts' }).first().click();
  await page.getByRole('button', { name: 'In Datei suchen (Ctrl+F)' }).click();
  const bar = page.getByRole('search', { name: 'Suche' });
  await bar.getByRole('searchbox', { name: 'Text suchen' }).fill('const wert');
  await expect(bar).toContainText('1 von 2');
  await check(page, `${ui}-find-diff-860-de`);
});
