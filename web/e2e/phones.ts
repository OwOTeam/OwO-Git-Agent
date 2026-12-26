import { test as base, type Page } from '@playwright/test';

/**
 * The first users sit at computers, so tests at the width of a phone are left
 * out, to save time. `PHONES=1` brings them back.
 */
const PHONES = process.env.PHONES === '1';
const NARROWEST = 600;

function leftOut(width: number) {
  return !PHONES && width < NARROWEST;
}

/** The widths to look at, for a test that goes through several. */
export function widths(all: readonly number[]) {
  return all.filter((width) => !leftOut(width));
}

/** A look at a phone in the middle of a test, which goes on afterwards. */
export async function onPhone(page: Page, size: { width: number; height: number }, look: () => Promise<unknown>) {
  if (leftOut(size.width)) return;
  const before = page.viewportSize()!;
  await page.setViewportSize(size);
  await look();
  await page.setViewportSize(before);
}

/** A test that makes its window as narrow as a phone ends there. */
export const test = base.extend({
  page: async ({ page }, use, info) => {
    const resize = page.setViewportSize.bind(page);
    page.setViewportSize = async (size) => {
      info.skip(leftOut(size.width), 'phones are left out, see phones.ts');
      await resize(size);
    };
    await use(page);
  },
});
