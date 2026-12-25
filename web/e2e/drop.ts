import type { Page } from '@playwright/test';
import { expect } from './world';

/** Lets go of real files in the middle of the window, as a file manager does. */
export async function drop(page: Page, ...files: string[]) {
  const client = await page.context().newCDPSession(page);
  const data = { items: [], files, dragOperationsMask: 1 };
  const { width, height } = page.viewportSize()!;
  for (const type of ['dragEnter', 'dragOver', 'drop'] as const) {
    await client.send('Input.dispatchDragEvent', { type, x: width / 2, y: height / 2, data });
    // The words are in the language of the page.
    if (type === 'dragOver') await expect(page.locator('.drop-area__card strong')).toBeVisible();
  }
}
