import AxeBuilder from '@axe-core/playwright';
import type { Page } from '@playwright/test';
import { settled } from './checks';
import { expect, open, test } from './world';

/** Puts the mouse on every button that can be seen, and lists those whose words are hard to read then. */
async function hardToRead(page: Page) {
  const found: string[] = [];
  const buttons = page.locator('button:enabled:not([aria-disabled=true]):visible');
  const count = await buttons.count();
  expect(count).toBeGreaterThan(5);
  for (let at = 0; at < count; at++) {
    const button = buttons.nth(at);
    if (!(await button.innerText()).trim()) continue;
    await button.evaluate((element) => {
      document.querySelector('[data-under-mouse]')?.removeAttribute('data-under-mouse');
      element.setAttribute('data-under-mouse', '');
      element.scrollIntoView({ block: 'nearest' });
    });
    const place = await button.boundingBox();
    if (!place) continue;
    await page.mouse.move(place.x + place.width / 2, place.y + place.height / 2);
    // Something may lie on top of it, such as the bar at the bottom.
    if (!(await button.evaluate((element) => element.matches(':hover')))) continue;
    await settled(page);
    const { violations } = await new AxeBuilder({ page }).include('[data-under-mouse]').withRules(['color-contrast']).analyze();
    for (const { nodes } of violations) {
      for (const { any } of nodes) found.push(`${(await button.innerText()).trim().slice(0, 40)}: ${any[0]?.message}`);
    }
  }
  return found;
}

for (const scheme of ['light', 'dark'] as const) {
  test(`the words under the mouse can be read: ${scheme}`, async ({ page, world }) => {
    test.slow();
    await page.emulateMedia({ colorScheme: scheme });
    const repo = world.repo('notes');
    repo.write('notes.md', '# Notes\n\nOne.\n');
    repo.commit('first');
    repo.write('notes.md', '# Notes\n\nTwo.\n');
    await open(page, world, [repo]);
    await expect(page.locator('.md__page')).toBeVisible();
    expect(await hardToRead(page)).toEqual([]);

    // Windows lie higher up, on a lighter ground in the dark.
    await page.getByRole('button', { name: 'Settings', exact: true }).first().click();
    await expect(page.getByRole('dialog')).toBeVisible();
    expect(await hardToRead(page)).toEqual([]);
  });
}
