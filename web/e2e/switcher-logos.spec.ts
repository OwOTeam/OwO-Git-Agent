import { writeFileSync } from 'node:fs';
import { png } from './samples';
import { expect, open, test } from './world';

test('quick switcher shows a logo per project and follows a change', async ({ page, world }) => {
  const withLogo = world.repo('alpha');
  writeFileSync(`${withLogo.path}/logo.png`, png(32, 32, [200, 60, 60]));
  withLogo.commit('feat: add a logo');
  const withoutLogo = world.repo('cryptic');
  withoutLogo.write('data.xyz', 'nothing readable here\n');
  withoutLogo.commit('feat: start');

  await open(page, world, [withLogo, withoutLogo]);
  await page.keyboard.press('Control+k');
  const list = page.getByRole('listbox', { name: 'Projects' });
  const alpha = list.getByRole('option', { name: /alpha/ });
  const cryptic = list.getByRole('option', { name: /cryptic/ });
  // The one with a picture shows it; the other falls back to its initials.
  await expect(alpha.locator('img.logo')).toBeVisible();
  await expect(cryptic.locator('.logo--letters')).toHaveAttribute('data-letters', /.+/);
  await page.keyboard.press('Escape');

  // Changing the logo in the project's settings is picked up at once.
  await page.getByRole('button', { name: 'Settings for alpha' }).click();
  await page.getByRole('radio', { name: 'Icon of the language' }).check();
  await page.getByRole('button', { name: 'Save' }).click();
  await expect(page.getByRole('dialog')).toHaveCount(0);

  await page.keyboard.press('Control+k');
  const changed = page.getByRole('listbox', { name: 'Projects' }).getByRole('option', { name: /alpha/ });
  await expect(changed.locator('img.logo')).toHaveCount(0);
  await expect(changed.locator('.logo--letters')).toHaveAttribute('data-letters', /.+/);
});

test('quick switcher keeps long names and paths readable at 320px', async ({ page, world }) => {
  await page.setViewportSize({ width: 320, height: 860 });
  const repo = world.repo('a-rather-long-project-name-to-try-the-quick-switcher-at-a-narrow-width');
  repo.write('main.rs', 'fn main() {}\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  await page.keyboard.press('Control+k');
  await page.keyboard.type('long');
  const option = page.getByRole('option');
  await expect(option).toHaveCount(1);
  await expect(option.locator('.logo')).toBeVisible();
  // The row itself never has to scroll: the logo keeps its place and the
  // name and path give way instead of running past the dialog.
  const overflow = await option.evaluate((element) => element.scrollWidth - element.clientWidth);
  expect(overflow).toBeLessThanOrEqual(1);
});
