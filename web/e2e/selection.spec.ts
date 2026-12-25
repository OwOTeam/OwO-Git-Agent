import type { Locator, Page } from '@playwright/test';
import { settled } from './checks';
import { expect, open, openView, test } from './world';

/** What is selected after three quick clicks on it, which take the whole line. */
async function taken(page: Page, text: Locator) {
  await page.evaluate(() => getSelection()?.removeAllRanges());
  await text.click({ clickCount: 3 });
  return page.evaluate(() => String(getSelection() ?? '').trim());
}

test('the words of the program cannot be selected, and the content can', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('menu.txt', 'one\n');
  repo.commit('feat: a menu\n\nIt lists what there is.');
  repo.write('menu.txt', 'one\ntwo\n');
  await open(page, world, [repo]);
  await openView(page, 'History');
  await page.getByRole('list', { name: 'History' }).getByRole('button', { name: /feat: a menu/ }).first().click();
  const id = repo.git('rev-parse', 'HEAD').trim();
  await expect(page.getByText(id)).toBeVisible();
  await settled(page);

  expect(await taken(page, page.getByRole('heading', { name: 'Details' }))).toBe('');
  expect(await taken(page, page.getByText('Author', { exact: true }))).toBe('');
  expect(await taken(page, page.getByRole('heading', { name: 'feat: a menu' }))).toBe('feat: a menu');
  expect(await taken(page, page.getByText('It lists what there is.'))).toBe('It lists what there is.');
  expect(await taken(page, page.getByText(id))).toBe(id);
  expect(await taken(page, page.getByText('ann@example.com').last())).toContain('ann@example.com');

  // Everything at once takes the content and leaves the program out.
  await page.evaluate(() => getSelection()?.removeAllRanges());
  await page.keyboard.press('Control+a');
  const all = await page.evaluate(() => String(getSelection()));
  expect(all).toContain('It lists what there is.');
  expect(all).not.toContain('Details');

  await page.getByRole('tab', { name: /^Changes/ }).click();
  await page.getByRole('button', { name: /menu\.txt/ }).first().click();
  expect(await taken(page, page.getByRole('cell', { name: 'two' }))).toContain('two');

  // Fields work as always, also where a label is around them.
  const field = page.getByRole('textbox', { name: 'Commit message' });
  await field.fill('feat: more');
  await field.press('Control+a');
  await page.keyboard.type('fix');
  await expect(field).toHaveValue('fix');
  for (const input of await page.locator('input:visible, textarea:visible').all()) {
    expect(await input.evaluate((element) => getComputedStyle(element).userSelect)).toBe('text');
  }
});
