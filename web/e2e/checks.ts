import AxeBuilder from '@axe-core/playwright';
import type { Locator, Page } from '@playwright/test';
import { appendFileSync, mkdirSync } from 'node:fs';
import { uneven } from './even';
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
    // Questions, menus and cards lie on top of everything, but not on the strip
    // that moves the window, and they end where the window ends.
    const strip = document.querySelector('.winbar')?.getBoundingClientRect().bottom ?? 0;
    const tooHigh = [...document.querySelectorAll('dialog:modal, [popover]:popover-open')].filter((element) => {
      const box = element.getBoundingClientRect();
      return box.top < strip - 1 || box.bottom > innerHeight + 1;
    });
    // Text that is meant to end in "…" says so in its style.
    const cut = visible.filter(
      (element) =>
        element.matches('button, h1, h2, h3') &&
        // It runs through because the mouse happens to be on it.
        !element.hasAttribute('data-marquee') &&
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
      // The colours over a field of one line scroll with it.
      if (element.matches('.writing__mirror')) return false;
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
    // A label says how something is. It must not be pushed out of its row by a long title.
    const pushed = [...document.querySelectorAll('.tag, .badge')].filter((element) => {
      if (!element.checkVisibility({ visibilityProperty: true })) return false;
      const { left, right } = element.getBoundingClientRect();
      for (let at = element.parentElement; at; at = at.parentElement) {
        const { overflowX } = getComputedStyle(at);
        if (overflowX === 'auto' || overflowX === 'scroll') return false;
        const box = at.getBoundingClientRect();
        if (overflowX !== 'visible' && (right > box.right + 1 || left < box.left - 1)) return true;
      }
      return false;
    });
    // Areas that scroll up and down must not also scroll sideways.
    const sideways = [...document.querySelectorAll('.pane, .sheet-b, .window-b, .split__list, .content, .dialog__body')].filter(
      (element) => element.checkVisibility() && element.scrollWidth > element.clientWidth + 1,
    );
    // The page itself never scrolls, only parts of it.
    const root = document.documentElement;
    const longer = root.scrollHeight > innerHeight ? [root] : [];
    // Buttons along the top have one line of text, however narrow it gets.
    const wrapped = [...document.querySelectorAll('.top button span, .topbar button span')].filter(
      (element) => element.getClientRects().length > 1,
    );
    // Boxes with a colour of their own are as tall and as wide as what they contain.
    // The ground of a quiet button reaches 8 px beyond the line on which its words stand (parts/edges.css).
    const quiet = '.button--quiet:last-child, .btn.quiet:last-child';
    const spills = (element: HTMLElement) =>
      element.scrollHeight > element.clientHeight + 2 || element.scrollWidth > element.clientWidth + (element.querySelector(quiet) ? 8 : 2);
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
    // A row of peers has at most one main action. Destructive confirmations
    // have a footer of their own and never compete with a blue submit button.
    const main = 'button:is(.btn.primary, .button--primary)';
    const destructive = 'button:is(.btn.danger, .button--danger)';
    const wrongActions = visible.filter((item) => {
      if (item.matches(destructive) && !item.closest('dialog :is(.window-f, .dialog__footer)')) return true;
      if (!item.matches(main + ', ' + destructive)) return false;
      return [...item.parentElement!.children].some((other) =>
        other !== item && other.matches(main + ', ' + destructive) && other.checkVisibility({ visibilityProperty: true }),
      );
    });
    // Longer groups, such as those in GitHub, have an underline. The views in the
    // glass toolbar keep their round ground, as the owner wants it.
    const navigation = [...document.querySelectorAll('.seg > :is([aria-selected=true], [aria-pressed=true])')]
      .filter((chosen) => {
        if (!chosen.checkVisibility({ visibilityProperty: true })) return false;
        const long = chosen.parentElement!.children.length > 4 && !chosen.closest('.top > .views');
        const line = getComputedStyle(chosen).borderBottomWidth === '2px' ||
          getComputedStyle(chosen, '::before').height === '2px';
        return line !== long;
      });
    // A name, icon or count must not cover its neighbour's. Checked inside the
    // rows where tabs, labels and chips repeat; an item's own icon, name and
    // count may touch, only a different item's parts may not.
    const crowded: string[] = [];
    for (const rail of document.querySelectorAll('.model-panel__rail')) {
      const buttons = [...rail.querySelectorAll('button')].filter((button) => button.checkVisibility());
      let before: DOMRect | undefined;
      for (const button of buttons) {
        const box = button.getBoundingClientRect();
        if (before && box.top < before.bottom - 1 && box.left < before.right - 1 &&
          box.bottom > before.top + 1 && box.right > before.left + 1) crowded.push(`Overlapping source row: ${button.textContent}`);
        before = box;
        const walker = document.createTreeWalker(button, NodeFilter.SHOW_TEXT);
        for (let node = walker.nextNode(); node; node = walker.nextNode()) {
          if (!node.textContent?.trim()) continue;
          const text = document.createRange();
          text.selectNodeContents(node);
          const clipping = getComputedStyle(node.parentElement!).textOverflow === 'ellipsis';
          for (const rect of text.getClientRects()) {
            if (rect.top < box.top - 1 || rect.bottom > box.bottom + 1 ||
              (!clipping && (rect.left < box.left - 1 || rect.right > box.right + 1))) {
              crowded.push(`Text outside its source row: ${node.textContent}`);
            }
          }
        }
      }
    }
    for (const row of document.querySelectorAll('.tab-set, .more-views, .tabline, .labels')) {
      const items = [...row.children].filter((item) => (item as HTMLElement).checkVisibility({ visibilityProperty: true }));
      const parts = items.flatMap((item) =>
        [...item.querySelectorAll<HTMLElement>('*')]
          .filter((part) => [...part.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent!.trim()))
          .map((part) => ({ item, box: part.getBoundingClientRect(), text: part.textContent!.trim().slice(0, 30) })),
      );
      for (const a of parts) {
        for (const b of parts) {
          if (a.item === b.item) continue;
          const beside = a.box.right <= b.box.left + 1 || b.box.right <= a.box.left + 1;
          const above = a.box.bottom <= b.box.top + 1 || b.box.bottom <= a.box.top + 1;
          if (!beside && !above && a.box.width > 1 && b.box.width > 1) crowded.push(`${a.text} on ${b.text}`);
        }
      }
    }
    // A button that is only a picture has it in its middle. Room kept for words that are hidden pushes it aside.
    for (const button of document.querySelectorAll('button, a')) {
      // A lamp belongs to the corner of the picture of its project.
      if (button.matches('.lamp') || !button.checkVisibility({ visibilityProperty: true })) continue;
      const seen = [...button.querySelectorAll('*')].filter((part) => part.checkVisibility() && part.getBoundingClientRect().width > 1);
      const pictures = seen.filter((part) => part.matches('svg'));
      const wordy = [button, ...seen].some((part) => !part.closest('svg') && [...part.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent!.trim()));
      const box = button.getBoundingClientRect();
      if (wordy || pictures.length !== 1 || box.width > box.height * 1.3) continue;
      const picture = pictures[0]!.getBoundingClientRect();
      const aside = picture.left + picture.width / 2 - box.left - box.width / 2;
      if (Math.abs(aside) > 1) crowded.push(`Picture ${aside.toFixed(1)}px beside the middle: ${button.outerHTML.slice(0, 140)}`);
    }
    return [
      ...[...outside, ...tooHigh, ...cut, ...words, ...squeezed, ...pushed, ...sideways, ...longer, ...wrapped, ...spilling, ...wrongActions, ...navigation].map(
        ({ clientWidth, scrollWidth, clientHeight, scrollHeight, outerHTML }) =>
          `${clientWidth}/${scrollWidth} x ${clientHeight}/${scrollHeight} ${outerHTML.slice(0, 140)}`,
      ),
      ...crowded,
    ];
  });
}

/** Panels and lists have arrived at their place: nothing has moved for three pictures in a row. */
export const settled = (page: Page) =>
  page.evaluate(async () => {
    const moving = () =>
      document.getAnimations().some((item) => {
        // Things that turn for ever, such as the sign for "busy", do not count.
        const endless = item.effect?.getTiming().iterations === Infinity;
        // Neither does a lamp: it breathes with the beat of the page.
        const target = item.effect instanceof KeyframeEffect ? item.effect.target : null;
        return !endless && !target?.closest('.lamp-dots') && item.playState === 'running';
      });
    for (let still = 0; still < 3; still = moving() ? 0 : still + 1) {
      await new Promise(requestAnimationFrame);
    }
  });

/** Everything is in its place, and nothing makes the page larger than the window. */
async function inPlace(page: Page, name: string) {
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
}

async function shoot(page: Page, name: string) {
  if (!SHOTS) return;
  mkdirSync(SHOTS, { recursive: true });
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
}

/**
 * Only the places and a picture, for many steps with the same controls around
 * them. At least one of them needs `check`.
 */
export async function checkPlaces(page: Page, name: string) {
  await inPlace(page, name);
  await shoot(page, name);
}

export async function check(page: Page, name: string) {
  await inPlace(page, name);
  // Something that is fading in or out is hard to read for a moment, too.
  await expect(async () => {
    await settled(page);
    expect(await barriers(page), name).toEqual([]);
    // One look at a long page takes more than ten seconds while other tests run beside it.
  }).toPass({ timeout: 30_000 });
  // To look through all pages at once. Otherwise it is a fault like any other.
  const log = process.env.EVEN_LOG;
  let apart: Awaited<ReturnType<typeof uneven>> = [];
  // A button that has just come alive fades to its ground, and in the first picture of that it has none.
  await expect(async () => {
    await settled(page);
    apart = await uneven(page);
    // Where a line breaks depends on the letters of the system, so that is only told.
    if (!log) expect(apart.filter(({ rule }) => rule !== 'broken'), name).toEqual([]);
  }).toPass({ timeout: 5_000 });
  if (log) for (const one of apart) appendFileSync(log, `${JSON.stringify({ name, ...one })}\n`);
  await shoot(page, name);
}

/** Text in this area that is too pale. Areas that are `inert` are left out by axe, so whoever asks makes them readable first. */
export async function tooPale(page: Page, area: string): Promise<string[]> {
  await settled(page);
  const { violations } = await new AxeBuilder({ page }).include(area).withRules(['color-contrast']).analyze();
  return violations.flatMap(({ nodes }) => nodes.map(({ target, failureSummary }) => `${String(target)}: ${failureSummary}`));
}

/** What keeps people from reading or using the page. */
async function barriers(page: Page): Promise<string[]> {
  const { violations } = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21aa', 'wcag22aa'])
    .analyze();
  // Something that is just moving under a bar that stays in place is small only
  // until one scrolls on, and under a message until that is closed.
  const underBar = (selector: string) =>
    page.locator(selector).first().evaluate((element) => {
      const { top, bottom } = element.getBoundingClientRect();
      return [...document.querySelectorAll('*')].some((bar) => {
        if (bar.contains(element)) return false;
        if (getComputedStyle(bar).position !== 'sticky' && !bar.matches('.on-top > *')) return false;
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
  return found;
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

/**
 * What people would call the colour of a label: of its ground, or where the
 * ground is grey, of its picture, or else of its words.
 */
export async function colourOf(label: Locator) {
  return label.evaluate((element) => {
    const pen = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!;
    const name = (value: string) => {
      pen.clearRect(0, 0, 1, 1);
      pen.fillStyle = value;
      pen.fillRect(0, 0, 1, 1);
      const [r = 0, g = 0, b = 0] = pen.getImageData(0, 0, 1, 1).data;
      const most = Math.max(r, g, b);
      const span = most - Math.min(r, g, b);
      if (span < 6) return 'grey';
      const turn = most === r ? ((g - b) / span) * 60 : most === g ? 120 + ((b - r) / span) * 60 : 240 + ((r - g) / span) * 60;
      const hue = (turn + 360) % 360;
      if (hue < 14 || hue > 330) return 'red';
      if (hue < 38) return 'orange';
      if (hue < 65) return 'yellow';
      if (hue > 90 && hue < 180) return 'green';
      // The greys of the classic interface have a little blue in them.
      return span > 90 ? 'blue' : 'grey';
    };
    const picture = element.querySelector('svg');
    const ground = name(getComputedStyle(element).backgroundColor);
    return ground === 'grey' ? name(getComputedStyle(picture ?? element).color) : ground;
  });
}

/** Where the bars at the top end, in either interface. On a phone, the tabs are at the bottom. */
const endOfBars = (page: Page) =>
  page.evaluate(() => {
    const bars = document.querySelectorAll('header.top, .topbar, .operation, .project__main > .leak-bar, .project__main > .submodule-bar, .tabs--main');
    const boxes = [...bars].map((bar) => bar.getBoundingClientRect());
    return Math.max(...boxes.filter((box) => box.top < innerHeight / 2).map((box) => box.bottom));
  });

/** So far a message is from the edge on the right and from the bars above it. */
const DISTANCE = { right: 16, above: 8 };

/**
 * A message is at the one place there is, with the same distances in both
 * interfaces, and the window that is open can be closed. Returns the place.
 */
export async function inItsPlace(page: Page, words: string | RegExp) {
  const message = page.locator('.toast, .notice').filter({ hasText: words }).first();
  await expect(message).toBeInViewport({ ratio: 1 });
  await settled(page);
  const { width } = page.viewportSize()!;
  const box = (await message.boundingBox())!;
  const close = page.locator('dialog[open] [data-close], .sheet:not([hidden]) .sheet-h > button').last();
  let above = await endOfBars(page);
  if (await close.isVisible()) {
    // Nothing lies on it. If it would be under the message, that begins below it.
    await close.click({ trial: true });
    const button = (await close.boundingBox())!;
    if (Math.abs(box.y - DISTANCE.above - button.y - button.height) < 1) above = button.y + button.height;
  }
  // A bar can end at half a pixel. The messages begin at a whole one.
  expect({ right: Math.round(width - box.x - box.width), above: Math.round(box.y) - Math.round(above) }).toEqual(DISTANCE);
  expect(Math.round(box.width)).toBe(Math.min(400, width - 32));
  return Math.round(box.y);
}
