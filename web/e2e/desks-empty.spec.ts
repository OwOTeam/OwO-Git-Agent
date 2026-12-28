import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { call, expect, open, openView, speak, test } from './world';
import { workshop } from './workshop';

const block = (page: Page) => page.locator('.desks__start');

test('without a conversation, what to do and the switches are one block', async ({ page, world, ui }) => {
  // The one project has conversations, so these may be read. The other has none.
  const [busy, quiet] = [workshop(world), world.repo('quiet')];
  quiet.write('a.txt', '1\n');
  quiet.commit('feat: start');
  await open(page, world, [quiet, busy]);
  const { projects } = await call(page, 'GET', '/projects');
  await page.evaluate((all) => all.forEach((id: string) => localStorage.setItem(`owo-board-part:${id}`, 'desks')), projects.map(({ id }: { id: string }) => id));
  for (const [language, theme, width, board] of [
    ['en', 'light', 1360, 'Board'],
    ['zh-CN', 'dark', 1920, '看板'],
    ['de', 'light', 860, 'Board'],
  ] as const) {
    await page.setViewportSize({ width, height: 900 });
    await page.emulateMedia({ colorScheme: theme });
    await speak(page, language);
    await openView(page, board);
    await expect(block(page).getByRole('switch')).toHaveCount(2);
    await settled(page);
    const [outside, inside] = [(await page.locator('.desks').boundingBox())!, (await block(page).boundingBox())!];
    expect(inside.width).toBeLessThanOrEqual(577);
    expect(Math.abs(outside.x + outside.width / 2 - inside.x - inside.width / 2)).toBeLessThanOrEqual(1);
    const [first, second] = await Promise.all([0, 1].map((at) => block(page).getByRole('switch').nth(at).boundingBox()));
    // One below the other, and both at the same edge.
    expect(first!.x).toBe(second!.x);
    expect(second!.y).toBeGreaterThan(first!.y + first!.height);
    // The switches keep their distance from the frame around them.
    const frame = await block(page).locator('.desks__follow').first().evaluate((element) => {
      const card = element.closest('.desks__start > *')!;
      return { space: element.getBoundingClientRect().left - card.getBoundingClientRect().left, edge: getComputedStyle(card).boxShadow !== 'none' || getComputedStyle(card).borderTopWidth !== '0px' || getComputedStyle(card).backgroundColor !== 'rgba(0, 0, 0, 0)' };
    });
    expect(frame.edge).toBe(true);
    expect(frame.space).toBeGreaterThanOrEqual(12);
    await check(page, `${ui}-desks-empty-${language}-${width}`);
  }
  // Nothing can be opened yet, so nobody is told how.
  await expect(page.getByText(/Öffne einen Arbeitsplatz/)).toHaveCount(0);
});
