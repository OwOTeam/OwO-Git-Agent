import type { Page } from '@playwright/test';
import { settled } from './checks';
import { expect, open, openView, test } from './world';

const top = (page: Page) => page.locator('dialog:modal, .sheet:not([hidden])').last();

/** Clicks into the lower left corner of the window, where no dialog reaches. */
async function beside(page: Page) {
  await settled(page);
  await page.mouse.click(12, 800);
  await settled(page);
}

test('a click beside a window closes it, but not where something would be lost', async ({ page, world, ui }) => {
  await page.setViewportSize({ width: 1360, height: 860 });
  const repo = world.repo('shop');
  repo.write('menu.txt', 'one\n');
  repo.commit('feat: a menu');
  repo.write('menu.txt', 'two\n');
  await open(page, world, [repo]);

  // Settings are in effect at once, so there is nothing to lose.
  await page.keyboard.press('Control+,');
  await expect(top(page)).toBeVisible();
  await settled(page);
  const tabs = top(page).getByRole('tablist');
  const area = top(page).locator('.sheet-b, .dialog__body > .settings');
  const before = await tabs.boundingBox();
  await area.evaluate((element) => { element.scrollTop = element.scrollHeight; });
  await expect.poll(() => area.evaluate((element) => element.scrollTop)).toBeGreaterThan(0);
  // Its end stays in place while it scrolls: a line, or in glass a short fade.
  if (ui === 'glass') await expect(area).not.toHaveCSS('mask-image', 'none');
  else await expect(area).toHaveCSS('border-bottom-width', '1px');
  expect(await tabs.boundingBox()).toEqual(before);
  await top(page).getByText('Ask before every action').first().click();
  await beside(page);
  await expect(page.locator('dialog:modal, .sheet:not([hidden])')).toHaveCount(0);

  // The search for a project.
  await page.keyboard.press('Control+k');
  await page.keyboard.type('sh');
  await beside(page);
  await expect(page.locator('dialog:modal')).toHaveCount(0);

  // What was typed would be gone, until it is taken back.
  await page.getByRole('button', { name: 'Add projects' }).first().click();
  const folder = page.getByRole('dialog').getByRole('textbox', { name: 'Folder' });
  await expect(folder).toBeVisible();
  await settled(page);
  expect((await top(page).boundingBox())!.y).toBeGreaterThanOrEqual(16);
  const close = top(page).getByRole('button', { name: 'Close', exact: true }).first();
  await expect(close).toHaveText('');
  await expect(close.locator('svg')).toHaveCount(1);
  await folder.fill('/somewhere');
  await beside(page);
  await expect(folder).toHaveValue('/somewhere');
  await folder.fill('');
  await beside(page);
  await expect(folder).toBeHidden();

  // Marking text and letting go outside is no click beside it.
  await page.getByRole('button', { name: 'Add projects' }).first().click();
  await settled(page);
  const field = (await folder.boundingBox())!;
  await page.mouse.move(field.x + 20, field.y + field.height / 2);
  await page.mouse.down();
  await page.mouse.move(12, 800, { steps: 4 });
  await page.mouse.up();
  await expect(folder).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(folder).toBeHidden();

  // A warning wants an answer.
  await page.getByRole('tab', { name: /^Changes/ }).click();
  await page.getByRole('button', { name: 'Discard changes in menu.txt' }).click();
  await expect(top(page)).toBeVisible();
  const footer = top(page).locator('.dialog__footer, .window-f');
  await expect(footer.locator('.danger, .button--danger')).toHaveText('Discard changes');
  await expect(footer.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await settled(page);
  const bottom = (await footer.boundingBox())!;
  const danger = (await footer.locator('.danger, .button--danger').boundingBox())!;
  expect(bottom.y + bottom.height - danger.y - danger.height).toBeGreaterThanOrEqual(16);
  await beside(page);
  await expect(top(page)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('dialog:modal')).toHaveCount(0);

  // Beside any other question means no.
  await openView(page, 'Branches and backups');
  await page.getByRole('textbox', { name: /^Name of a new branch/ }).fill('feat/x');
  await page.getByRole('button', { name: 'Create', exact: true }).click();
  await expect(top(page)).toContainText('Create the branch feat/x?');
  await beside(page);
  await expect(page.locator('dialog:modal')).toHaveCount(0);
  expect(repo.git('branch', '--list', 'feat/x').trim()).toBe('');
});
