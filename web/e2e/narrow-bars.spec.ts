import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { test } from './outside';
import { widths } from './phones';
import { call, expect, open, openView, speak } from './world';

/** The room before the first tab, and between the last one and “More”. */
const gaps = (page: Page) =>
  page.evaluate(() => {
    const bar = document.querySelector('.tabs:has(> .tab-set)')!;
    const tabs = [...bar.querySelectorAll('.tab-set > button')].map((button) => button.getBoundingClientRect());
    const more = bar.querySelector('.more-views')!.getBoundingClientRect();
    return [tabs[0]!.left - bar.getBoundingClientRect().left, more.left - tabs.at(-1)!.right].map(Math.round);
  });

/** Where a name, an icon or a count ends up, and whether it overlaps a neighbour. */
async function overlaps(page: Page) {
  return page.evaluate(() => {
    const wrong: string[] = [];
    const buttons = [...document.querySelectorAll<HTMLElement>('.tabs :is(.tab-set, .more-views) > button')];
    const parts = buttons.flatMap((button) =>
      [...button.querySelectorAll<HTMLElement>(':scope > :is(span, svg, .badge)')].map((element) => ({
        element,
        button,
        box: element.getBoundingClientRect(),
        text: element.textContent || 'icon',
      })),
    );
    for (const { element, button, box, text } of parts) {
      for (const other of parts) {
        if (other.button === button) continue; // Same tab: its own icon, name and count may touch.
        const beside = box.right <= other.box.left || other.box.right <= box.left;
        const above = box.bottom <= other.box.top + 1 || other.box.bottom <= box.top + 1;
        if (!beside && !above && box.width > 0 && other.box.width > 0) {
          wrong.push(`${text} on ${other.text}`);
        }
      }
      void element;
    }
    return wrong;
  });
}

test.describe('classic bottom bar: the count of one tab must not cover the name of another', () => {
  test.skip(({ ui }) => ui !== 'classic', 'only the classic interface uses a .badge for the count');

  for (const width of [320, 360, 390]) {
    test(`at ${width}px, in every language`, async ({ page, world }) => {
      await page.setViewportSize({ width, height: 844 });
      const repo = world.repo('shop');
      repo.write('a.txt', '1\n');
      repo.commit('feat: start');
      for (let at = 0; at < 15; at++) repo.write(`extra/file-${at}.txt`, 'x\n');
      await open(page, world, [repo]);
      for (const language of ['zh-CN', 'en', 'de'] as const) {
        await speak(page, language);
        for (const scheme of ['light', 'dark'] as const) {
          await page.emulateMedia({ colorScheme: scheme });
          await expect.poll(() => overlaps(page)).toEqual([]);
          // Short names do not make the tabs huddle in the middle: they begin at the edge, and end where “More” begins.
          expect(await gaps(page)).toEqual([0, 0]);
          if (width === 320 && language === 'zh-CN' && scheme === 'light') await check(page, 'classic-narrow-at-320');
        }
      }
    });
  }

  test('a count of 120 does not reach past its own tab either', async ({ page, world }) => {
    await page.setViewportSize({ width: 320, height: 844 });
    const repo = world.repo('shop');
    repo.write('a.txt', '1\n');
    repo.commit('feat: start');
    for (let at = 0; at < 120; at++) repo.write(`extra/file-${at}.txt`, 'x\n');
    await open(page, world, [repo]);
    await speak(page, 'zh-CN');
    await expect.poll(() => overlaps(page)).toEqual([]);
  });
});

test.describe('glass bottom bar: the selected tab must be told apart without reading its colour', () => {
  test.skip(({ ui }) => ui !== 'glass', 'only the glass interface moves views to a bottom tab bar');

  test('background and weight change, not only the colour of the text', async ({ page, world }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    const repo = world.repo('shop');
    repo.write('a.txt', '1\n');
    repo.commit('feat: start');
    await open(page, world, [repo]);
    const style = () =>
      page.evaluate(() => {
        const buttons = [...document.querySelectorAll<HTMLElement>('.tabs .tab-set > button')];
        const picked = buttons.find((button) => button.getAttribute('aria-selected') === 'true')!;
        const other = buttons.find((button) => button.getAttribute('aria-selected') !== 'true')!;
        const of = (element: HTMLElement) => {
          const style = getComputedStyle(element);
          return { background: style.backgroundColor, weight: style.fontWeight };
        };
        return { picked: of(picked), other: of(other) };
      });
    const { picked, other } = await style();
    expect(picked.background, 'selected background must differ from an unselected one').not.toBe(other.background);
    expect(picked.background, 'selected background must not be transparent').not.toBe('rgba(0, 0, 0, 0)');
    expect(picked.weight, 'selected weight must differ from an unselected one').not.toBe(other.weight);
  });
});

test.describe('glass, narrow: the top and bottom bars stay inside the window', () => {
  test.skip(({ ui }) => ui !== 'glass', 'only the glass interface floats a top and a bottom bar');

  const edges = (page: Page) =>
    page.evaluate(() => {
      const boxes = [...document.querySelectorAll<HTMLElement>('.top button, .tabs button')].map((element) => ({
        name: element.textContent || element.getAttribute('aria-label') || 'icon',
        left: element.getBoundingClientRect().left,
      }));
      return { boxes, scrollLeft: document.scrollingElement!.scrollLeft, overflow: document.documentElement.scrollWidth - innerWidth };
    });

  /** What makes the page wider than the window. Fixed boxes and those in something that cuts or scrolls cannot. */
  const wide = (page: Page) =>
    page.evaluate(() => {
      const counts = (element: Element) => {
        for (let at: Element | null = element; at; at = at.parentElement) {
          const { overflowX, position } = getComputedStyle(at);
          if (position === 'fixed' || (at !== element && at !== document.body && overflowX !== 'visible')) return false;
        }
        return true;
      };
      /** Text can stick out of the box it is in, unless that cuts it. */
      const right = (element: Element) => {
        const range = document.createRange();
        range.selectNodeContents(element);
        const words =
          getComputedStyle(element).overflowX === 'visible' &&
          [...element.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent!.trim());
        return Math.max(element.getBoundingClientRect().right, words ? range.getBoundingClientRect().right : 0) + scrollX;
      };
      return [...document.querySelectorAll('body *')]
        .filter((element) => right(element) > innerWidth + 0.5 && counts(element))
        .map((element) => `${element.tagName.toLowerCase()}.${element.getAttribute('class')} ends at ${Math.round(right(element))}`);
    });

  test('buttons stay on screen while the window narrows step by step', async ({ page, world }) => {
    const repo = world.repo('shop');
    repo.write('a.txt', '1\n');
    repo.commit('feat: start');
    await open(page, world, [repo]);
    for (let width = 820; width >= 320; width -= 10) {
      await page.setViewportSize({ width, height: 844 });
      const now = await edges(page);
      expect(now.overflow, `overflow at ${width}px`).toBeLessThanOrEqual(0);
      expect(now.scrollLeft, `page scroll at ${width}px`).toBe(0);
      for (const box of now.boxes) expect(box.left, `${box.name} at ${width}px`).toBeGreaterThanOrEqual(-1);
    }
    await check(page, 'glass-narrow-after-shrink');
  });

  test('buttons stay on screen when Ctrl+K opens at 320px', async ({ page, world }) => {
    await page.setViewportSize({ width: 320, height: 844 });
    const repo = world.repo('shop');
    repo.write('a.txt', '1\n');
    repo.commit('feat: start');
    await open(page, world, [repo]);
    await page.keyboard.press('Control+k');
    await expect(page.getByRole('listbox', { name: 'Projects' })).toBeVisible();
    // Checked while it is still open: the search input takes the focus, and
    // a browser may scroll the page to bring a focused element into view.
    const open_ = await edges(page);
    expect(open_.overflow, 'overflow while Ctrl+K is open').toBeLessThanOrEqual(0);
    expect(open_.scrollLeft, 'page scroll while Ctrl+K is open').toBe(0);
    for (const box of open_.boxes) expect(box.left, `${box.name} while Ctrl+K is open`).toBeGreaterThanOrEqual(-1);
    await page.keyboard.press('Escape');
    const now = await edges(page);
    expect(now.overflow, 'overflow after Ctrl+K').toBeLessThanOrEqual(0);
    expect(now.scrollLeft, 'page scroll after Ctrl+K').toBe(0);
    for (const box of now.boxes) expect(box.left, `${box.name} after Ctrl+K`).toBeGreaterThanOrEqual(-1);
    await check(page, 'glass-narrow-after-ctrl-k');
  });

  test('buttons stay on screen while resizing back and forth, with a wide font', async ({ page, world }) => {
    const repo = world.repo('shop');
    repo.write('a.txt', '1\n');
    repo.commit('feat: start');
    await open(page, world, [repo]);
    const widths = [820, 480, 320, 390, 340, 320, 650, 320];
    for (const width of widths) {
      await page.setViewportSize({ width, height: 844 });
      const now = await edges(page);
      expect(now.overflow, `overflow at ${width}px`).toBeLessThanOrEqual(0);
      expect(now.scrollLeft, `page scroll at ${width}px`).toBe(0);
      for (const box of now.boxes) expect(box.left, `${box.name} at ${width}px`).toBeGreaterThanOrEqual(-1);
    }
  });

  // The same way as in `names.spec.ts`, which once found the buttons outside:
  // with the marks beside the name, and a click on a tab at every width.
  test('buttons stay on screen while resizing with a very long branch name', async ({ page, world, outside }) => {
    const long = 'feature/2026-12-24-rework-the-whole-payment-and-invoice-workflow-for-customers';
    const repo = world.repo('shop');
    repo.write('a.txt', '1\n');
    repo.commit('feat: start');
    repo.git('remote', 'add', 'origin', 'https://github.com/ann/shop.git');
    repo.git('switch', '-q', '-c', long);
    repo.git('branch', `${long}-second-try`);
    outside.standings['ann/shop'] = { isPrivate: true, owner: { __typename: 'User', login: 'ann' } };
    await open(page, world, [repo]);
    await call(page, 'PUT', '/github/token', { token: 'token' });
    await page.reload();
    await expect(page.locator('.standing, .standing-mark').first()).toBeAttached();
    // All widths at once: where it begins says as much as what it is.
    const wrong: string[] = [];
    for (const width of widths([1920, 1360, 1024, 768, 390, 320])) {
      await page.setViewportSize({ width, height: 860 });
      for (const tab of ['History', 'Branches and backups']) {
        await page.getByRole('tab', { name: tab }).click();
        await settled(page);
        const now = await edges(page);
        const found = await wide(page);
        if (now.overflow > 0) found.push(`the page is ${now.overflow}px too wide`);
        if (now.scrollLeft) found.push(`the page is scrolled by ${now.scrollLeft}px`);
        for (const box of now.boxes) if (box.left < -1) found.push(`${box.name} begins at ${Math.round(box.left)}`);
        wrong.push(...found.map((what) => `${tab} at ${width}px: ${what}`));
      }
    }
    expect(wrong).toEqual([]);
  });
});

test('a window that gets narrow while the page is starting keeps its sidebar out of the way', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  // Its first picture is made for a wide window. That is what happens if somebody drags the edge just then.
  await page.addInitScript(() => {
    const really = Object.getOwnPropertyDescriptor(MediaQueryList.prototype, 'matches')!;
    Object.defineProperty(MediaQueryList.prototype, 'matches', {
      get(this: MediaQueryList) {
        const isDrawn = document.querySelector('#main') !== null;
        return isDrawn || !/width/.test(this.media) ? really.get!.call(this) : /min-width/.test(this.media);
      },
    });
  });
  await page.setViewportSize({ width: 860, height: 700 });
  await page.reload();
  await openView(page, 'History');
  await expect(page.getByRole('tab', { name: 'History' })).toHaveAttribute('aria-selected', 'true');
});
