import AxeBuilder from '@axe-core/playwright';
import type { Page } from '@playwright/test';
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
    // Areas that scroll up and down must not also scroll sideways.
    const sideways = [...document.querySelectorAll('.pane, .sheet-b, .split__list, .content, .dialog__body')].filter(
      (element) => element.checkVisibility() && element.scrollWidth > element.clientWidth + 1,
    );
    // Buttons along the top have one line of text, however narrow it gets.
    const wrapped = [...document.querySelectorAll('.top button span, .topbar button span')].filter(
      (element) => element.getClientRects().length > 1,
    );
    // Boxes with a colour of their own are as tall and as wide as what they contain.
    const spilling = [...document.querySelectorAll('div, section, figure, ul, li, article')].filter((element) => {
      const style = getComputedStyle(element);
      const coloured = style.backgroundColor !== 'rgba(0, 0, 0, 0)' || style.borderTopWidth !== '0px';
      return (
        coloured &&
        style.overflowY === 'visible' &&
        element.checkVisibility({ visibilityProperty: true }) &&
        element.clientHeight > 1 &&
        (element.scrollHeight > element.clientHeight + 2 || element.scrollWidth > element.clientWidth + 2)
      );
    });
    return [...outside, ...cut, ...sideways, ...wrapped, ...spilling].map((element) => element.outerHTML.slice(0, 140));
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
  const found = violations.map((item) => `${item.id}: ${item.nodes.map((node) => node.target).join(' | ')}`);
  expect(found, name).toEqual([]);
  if (SHOTS) {
    mkdirSync(SHOTS, { recursive: true });
    await page.screenshot({ path: `${SHOTS}/${name}.png` });
  }
}
