import AxeBuilder from '@axe-core/playwright';
import type { Locator, Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { expect } from './world';

const SHOTS = process.env.SCREENSHOTS;

/** Elements that stick out of the window, or whose text is cut off. */
async function badlyPlaced(page: Page) {
  return page.evaluate(() => {
    const scrolls = (element: Element) => {
      for (let at = element.parentElement; at; at = at.parentElement) {
        if (['auto', 'scroll', 'hidden', 'clip'].includes(getComputedStyle(at).overflowX)) return true;
      }
      return false;
    };
    const visible = [...document.querySelectorAll('button, input, select, textarea, h1, h2, h3, p, .tag, .badge')].filter(
      (element) => element.getBoundingClientRect().width > 1 && element.checkVisibility({ visibilityProperty: true }),
    );
    const outside = visible.filter((element) => {
      const box = element.getBoundingClientRect();
      return !scrolls(element) && (box.right > innerWidth + 1 || box.left < -1);
    });
    // Text that is meant to end in "…" says so in its style.
    const cut = visible.filter(
      (element) =>
        element.matches('button, h1, h2, h3') &&
        element.scrollWidth > element.clientWidth + 1 &&
        getComputedStyle(element).textOverflow !== 'ellipsis' &&
        getComputedStyle(element).overflowX !== 'visible',
    );
    // The same for text anywhere: whoever cannot read on has to see that there
    // is more. Text for screen readers is cut on purpose.
    const words = [...document.querySelectorAll<HTMLElement>('body *')].filter((element) => {
      const text = [...element.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent!.trim());
      // Text that runs through because the mouse happens to be on it shows everything.
      if (element.dataset.marquee !== undefined) return false;
      if (!text || element.clientWidth < 8 || !element.checkVisibility({ visibilityProperty: true })) return false;
      const style = getComputedStyle(element);
      const hides = ['hidden', 'clip'].includes(style.overflowX);
      return hides && element.scrollWidth > element.clientWidth + 1 && style.textOverflow !== 'ellipsis';
    });
    // "…" is fine as long as what is left can be recognized. Only the folder
    // of a file gives way completely, so that the name of the file stays.
    const squeezed = [...document.querySelectorAll<HTMLElement>('body *')].filter(
      (element) =>
        !element.matches('.place, .files__folder, .diff__hunk > span, .part-h > span') &&
        element.scrollWidth > element.clientWidth + 1 &&
        element.clientWidth < 48 &&
        getComputedStyle(element).textOverflow === 'ellipsis' &&
        getComputedStyle(element).display !== 'inline' &&
        element.checkVisibility({ visibilityProperty: true }) &&
        element.textContent!.trim() !== '',
    );
    // Areas that scroll up and down must not also scroll sideways.
    const sideways = [...document.querySelectorAll('.pane, .sheet-b, .window-b, .split__list, .content, .dialog__body')].filter(
      (element) => element.checkVisibility() && element.scrollWidth > element.clientWidth + 1,
    );
    // Buttons along the top have one line of text, however narrow it gets.
    const wrapped = [...document.querySelectorAll('.top button span, .topbar button span')].filter(
      (element) => element.getClientRects().length > 1,
    );
    // Boxes with a colour of their own are as tall and as wide as what they contain.
    const spills = (element: HTMLElement) =>
      element.scrollHeight > element.clientHeight + 2 || element.scrollWidth > element.clientWidth + 2;
    const spilling = [...document.querySelectorAll<HTMLElement>('div, section, figure, ul, li, article')].filter((element) => {
      const style = getComputedStyle(element);
      const coloured = style.backgroundColor !== 'rgba(0, 0, 0, 0)' || style.borderTopWidth !== '0px';
      const suspicious =
        coloured &&
        style.overflowY === 'visible' &&
        element.checkVisibility({ visibilityProperty: true }) &&
        element.clientHeight > 1 &&
        spills(element);
      if (!suspicious) return false;
      // Chrome can keep the size something had while it was moving in. A change
      // makes it measure again.
      const before = element.style.overflow;
      element.style.overflow = 'hidden';
      void element.scrollHeight;
      element.style.overflow = before;
      return spills(element);
    });
    return [...outside, ...cut, ...words, ...squeezed, ...sideways, ...wrapped, ...spilling].map(
      ({ clientWidth, scrollWidth, clientHeight, scrollHeight, outerHTML }) =>
        `${clientWidth}/${scrollWidth} x ${clientHeight}/${scrollHeight} ${outerHTML.slice(0, 140)}`,
    );
  });
}

/** Panels and lists have arrived at their place: nothing has moved for three pictures in a row. */
export const settled = (page: Page) =>
  page.evaluate(async () => {
    const moving = () =>
      document.getAnimations().some((item) => {
        // Things that turn for ever, such as the sign for "busy", do not count.
        const endless = item.effect?.getTiming().iterations === Infinity;
        return !endless && item.playState === 'running';
      });
    for (let still = 0; still < 3; still = moving() ? 0 : still + 1) {
      await new Promise(requestAnimationFrame);
    }
  });

export async function check(page: Page, name: string) {
  // An animation can begin right after everything stood still, when data
  // arrives late. It passes; a real defect stays, however often one looks.
  await expect(async () => {
    await settled(page);
    expect(await badlyPlaced(page), name).toEqual([]);
  }).toPass({ timeout: 5_000 });
  // Hidden elements can make the page taller than the window. Moving the focus
  // would then push everything up.
  const tooTall = await page.evaluate(() => document.documentElement.scrollHeight - innerHeight);
  expect(tooTall, name).toBeLessThanOrEqual(0);
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
  expect(overflow, name).toBeLessThanOrEqual(0);
  const { violations } = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa'])
    .analyze();
  // Something that is just moving under a bar that stays in place is small only
  // until one scrolls on.
  const underBar = (selector: string) =>
    page.locator(selector).first().evaluate((element) => {
      const { top, bottom } = element.getBoundingClientRect();
      return [...document.querySelectorAll('*')].some((bar) => {
        if (getComputedStyle(bar).position !== 'sticky' || bar.contains(element)) return false;
        const box = bar.getBoundingClientRect();
        return box.height > 0 && box.top < bottom && box.bottom > top;
      });
    });
  const found: string[] = [];
  for (const { id, nodes } of violations) {
    const targets: string[] = [];
    for (const { target } of nodes) {
      if (id !== 'target-size' || !(await underBar(String(target[0])))) targets.push(String(target));
    }
    if (targets.length) found.push(`${id}: ${targets.join(' | ')}`);
  }
  expect(found, name).toEqual([]);
  if (SHOTS) {
    mkdirSync(SHOTS, { recursive: true });
    await page.screenshot({ path: `${SHOTS}/${name}.png` });
  }
}

/**
 * How much of an area was drawn again although nothing changed. The program
 * looks again every few seconds, and also when its window is back in front.
 */
export async function movedMeanwhile(page: Page, area: Locator, address: string) {
  await area.evaluate((element) => {
    const seen = window as unknown as { moved: number };
    seen.moved = 0;
    const count = (changes: MutationRecord[]) => (seen.moved += changes.length);
    new MutationObserver(count).observe(element.parentElement!, { childList: true, subtree: true });
  });
  for (let time = 0; time < 3; time++) {
    const answer = page.waitForResponse((response) => response.url().includes(address));
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await (await answer).finished();
    // Colours from the background and pictures need a moment.
    await page.waitForTimeout(400);
  }
  return page.evaluate(() => (window as unknown as { moved: number }).moved);
}
