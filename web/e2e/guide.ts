import type { Page } from '@playwright/test';
import { BASIC } from '../src/logic/chapters';
import { expect } from './world';

/** From the first page of the guide to "Add projects", past all chapters, in any language. */
export async function throughFilm(page: Page, look: (part: 'film' | 'more') => Promise<void> = async () => {}) {
  await page.locator('.film-choose button').first().click();
  // Paused, so that a picture of it is always the same one.
  const pause = page.locator('.film-buttons [data-focus] button');
  await expect(pause).toBeFocused();
  await pause.click();
  await look('film');
  for (const { id } of BASIC) {
    await expect(page.locator('.film-scene')).toHaveAttribute('data-scene', id);
    await page.locator('.film-controls > button').click();
  }
  await expect(page.locator('.film-more')).toBeVisible();
  await look('more');
  await page.locator('.film-more footer button').click();
  await expect(page.locator('.guide-place')).toBeVisible();
}
