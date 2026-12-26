import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { talk } from './talks';
import { expect, open, openView, speak, test, type World } from './world';

/** A board with something in most of its columns. */
function shop(world: World) {
  const repo = world.repo('shop');
  repo.write('TODO.md', '- [ ] Paging of the list\n- [ ] Print the invoices\n- [x] Sign in\n');
  repo.commit('feat: start');
  talk(world, repo, 'a', {
    title: '[done] User list',
    request: 'Sort the user list by last login',
    reply: 'Sorted.\n\n## Not done yet\n- **Export the user list as a spreadsheet**: needs a decision about the columns\n- Remember the chosen order\n',
  });
  talk(world, repo, 'b', {
    title: '[WIP-backend] Single sign-on for customers',
    request: 'Let customers sign in with their own accounts',
    steps: { 'Write the endpoint': true, 'Build the form': false },
  });
  talk(world, repo, 'c', { title: '[paused] Mail service', request: 'Send mails through a queue', reply: 'Here is a plan.' });
  return repo;
}

/** What the lines above the columns begin and end with, measured from the columns. */
const edges = (page: Page) =>
  page.evaluate(() => {
    const lanes = document.querySelector('[data-tour=board-lanes]')!.getBoundingClientRect();
    const seen = (part: Element) => part.getBoundingClientRect().width > 0;
    return ['.board-line', '.capture-line', '.board-tools__line', '.finder__line'].map((name) => {
      const parts = [...document.querySelector(name)!.children].filter(seen);
      // The words of a quiet button stand on the edge, not the room around them.
      const words = (part: Element) => {
        const deep = [...part.querySelectorAll('button')];
        return deep.length && /read|help/.test(part.className) ? deep : [part];
      };
      const box = (part: Element) => {
        const { left, right } = part.getBoundingClientRect();
        const { paddingLeft, paddingRight, borderLeftWidth, borderRightWidth } = getComputedStyle(part);
        const quiet = part.matches(':is(.board-tools__help, .read-from) button');
        const room = (a: string, b: string) => (quiet ? Number.parseFloat(a) + Number.parseFloat(b) : 0);
        return { left: left + room(paddingLeft, borderLeftWidth), right: right - room(paddingRight, borderRightWidth) };
      };
      const tops = new Set(parts.map((part) => Math.round(part.getBoundingClientRect().top + part.getBoundingClientRect().height / 2)));
      return {
        name,
        start: Math.round(box(words(parts[0]!)[0]!).left - lanes.left),
        end: Math.round(lanes.right - box(words(parts.at(-1)!).at(-1)!).right),
        isOneLine: Math.max(...tops) - Math.min(...tops) <= 2,
      };
    });
  });

const LOOKS = [
  { width: 1360, language: 'zh-CN', theme: 'light', view: '看板' },
  { width: 1360, language: 'de', theme: 'dark', view: 'Board' },
  { width: 1920, language: 'zh-CN', theme: 'dark', view: '看板' },
  { width: 1920, language: 'en', theme: 'light', view: 'Board' },
] as const;

for (const { width, language, theme, view } of LOOKS) {
  test(`all lines of the board begin and end together, ${language}, ${width}`, async ({ page, world, ui }) => {
    await page.setViewportSize({ width, height: 1000 });
    await page.emulateMedia({ colorScheme: theme });
    await open(page, world, [shop(world)]);
    await speak(page, language);
    await openView(page, view);
    await expect(page.locator('.finder__line')).toBeVisible();
    await settled(page);
    for (const { name, start, end, isOneLine } of await edges(page)) {
      expect(Math.abs(start), `${name} begins`).toBeLessThanOrEqual(1);
      expect(Math.abs(end), `${name} ends`).toBeLessThanOrEqual(1);
      expect(isOneLine, `${name} is one line`).toBe(true);
    }
    // With all columns side by side, they end on one line, too.
    if (width === 1920) {
      const bottoms = await page.locator('[data-tour=board-lanes] > * > *').evaluateAll((lanes) => lanes.map((lane) => Math.round(lane.getBoundingClientRect().bottom)));
      expect(bottoms).toHaveLength(5);
      expect(Math.max(...bottoms) - Math.min(...bottoms)).toBeLessThanOrEqual(1);
    }
    await check(page, `${ui}-board-even-${language}-${width}`);
  });
}

test('in a narrow window the lines of the board fill it', async ({ page, world, ui }) => {
  await open(page, world, [shop(world)]);
  await openView(page, 'Board');
  for (const width of [700, 390]) {
    await page.setViewportSize({ width, height: 1000 });
    await expect(page.locator('.finder__line')).toBeVisible();
    await settled(page);
    const lanes = (await page.locator('[data-tour=board-lanes]').boundingBox())!;
    for (const name of ['.capture-line', '.board-tools__fill', '.finder__line']) {
      const last = (await page.locator(`${name} > :last-child`).boundingBox())!;
      expect(Math.abs(last.x + last.width - lanes.x - lanes.width), `${name} at ${width}`).toBeLessThanOrEqual(1);
    }
    // The words of a quiet button begin at the edge, also in the next line.
    const paddings = await page.locator('.board-tools__help button').evaluateAll((all) => [...new Set(all.map((one) => getComputedStyle(one).paddingInlineStart))]);
    expect(paddings).toHaveLength(1);
    await check(page, `${ui}-board-even-${width}`);
  }
});
