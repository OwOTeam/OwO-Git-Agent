import type { Page } from '@playwright/test';
import { check } from './checks';
import { diverged, expect, open, speak, test } from './world';

test.skip(({ ui }) => ui !== 'glass', 'only the glass interface moves views to a bottom tab bar');

/** What is wrong with the names and counts in the bar: cut, broken into lines, or covered. */
const badNames = (page: Page) =>
  page.evaluate(() => {
    const wrong: string[] = [];
    const parts = [...document.querySelectorAll<HTMLElement>('.tabs button > :is(span, svg)')].map((element) => {
      const range = document.createRange();
      range.selectNodeContents(element);
      const box = element.matches('svg') ? element.getBoundingClientRect() : range.getBoundingClientRect();
      const lines = new Set([...range.getClientRects()].map((one) => Math.round(one.top))).size;
      return { element, box, lines, text: element.textContent || 'icon' };
    });
    for (const { element, box, lines, text } of parts) {
      const tab = element.parentElement!.getBoundingClientRect();
      if (element.matches('span') && lines !== 1) wrong.push(`${text}: ${lines} lines`);
      if (element.scrollWidth > element.clientWidth + 1) wrong.push(`${text}: cut`);
      if (box.left < tab.left - 1 || box.right > tab.right + 1) wrong.push(`${text}: wider than its tab`);
      for (const other of parts) {
        if (other.element === element) continue;
        const beside = box.right <= other.box.left || other.box.right <= box.left;
        const above = box.bottom <= other.box.top + 1 || other.box.bottom <= box.top + 1;
        if (!beside && !above) wrong.push(`${text}: on ${other.text}`);
      }
    }
    return wrong;
  });

for (const width of [320, 390]) {
  test(`the bottom tab bar keeps every name whole beside the counts at ${width}px`, async ({ page, world }) => {
    await page.setViewportSize({ width, height: 844 });
    const repo = diverged(world);
    try {
      repo.git('merge', 'main');
    } catch {
      // The conflict is the point: it adds a fourth tab beside the others.
    }
    for (let at = 0; at < 120; at++) repo.write(`extra/file-${at}.txt`, 'x\n');
    await open(page, world, [repo]);
    for (const [language, conflicts, changes, more, tasks] of [
      ['de', 'Konflikte', 'Änderungen', 'Mehr', 'Aufgaben'],
      ['zh-CN', '冲突', '改动', '更多', '任务'],
      ['en', 'Conflicts', 'Changes', 'More', 'Tasks'],
    ] as const) {
      await speak(page, language);
      await page.getByRole('tab', { name: new RegExp(`^${conflicts} \\d+$`) }).click();
      await expect(page.getByRole('tab', { name: new RegExp(`^${changes} 1\\d\\d$`) })).toBeVisible();
      await expect.poll(() => badNames(page)).toEqual([]);
      await check(page, `tab-bar-${width}-${language}`);
      // The last button takes the name of the view that was chosen from it.
      await page.getByRole('button', { name: more, exact: true }).click();
      await page.getByRole('menuitemradio', { name: tasks, exact: true }).click();
      await expect(page.getByRole('button', { name: tasks, exact: true })).toBeVisible();
      await expect.poll(() => badNames(page)).toEqual([]);
    }
  });
}
