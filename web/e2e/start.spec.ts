import type { Page } from '@playwright/test';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { check } from './checks';
import { pdf } from './samples';
import { expect, open, test } from './world';

/** As when the network changes while something is loading. Then Chrome also
 * breaks off what comes from this computer. */
async function breakOff(page: Page, files: RegExp, times = Infinity) {
  const state = { left: times, asked: 0 };
  await page.route(files, (route) => {
    state.asked++;
    return state.left-- > 0 ? route.abort('connectionaborted') : route.continue();
  });
  return state;
}
const INTERFACE = /\/assets\/(glass|classic)-[^/]*\.js$/;
const heading = (page: Page) => page.getByRole('heading', { level: 1 });

test('the first start heals by itself, and the link still signs in', async ({ page, world }) => {
  // Without this file, nothing of the program runs. So the page loads again.
  const broken = await breakOff(page, /\/assets\/index-[^/]*\.js$/, 1);
  await page.goto(await world.start());
  await expect(page.locator('main')).toBeVisible({ timeout: 20_000 });
  expect(broken.asked).toBe(2);
  expect(await page.evaluate(() => [localStorage.getItem('owo-token') !== null, sessionStorage.getItem('owo-start-tries')])).toEqual([true, '0']);
});

test('whatever is broken off at the start is loaded again', async ({ page, world }) => {
  await open(page, world, [world.repo('shop')]);
  let loads = 0;
  page.on('load', () => loads++);
  for (const files of [INTERFACE, /\/assets\/(glass|classic|parts)-[^/]*\.css$/, /\/api\/v1\/settings$/]) {
    const broken = await breakOff(page, files, 1);
    loads = 0;
    await page.reload();
    await expect(heading(page)).toBeVisible();
    expect(broken.left, String(files)).toBeLessThan(0);
    // In place: this is quicker, and the project of a link is not forgotten.
    expect(loads).toBe(1);
    await page.unroute(files);
  }
  // The styles are really there.
  expect(await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--p-accent'))).not.toBe('');
});

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360, title: 'The interface did not load', again: 'Load again' },
  { language: 'zh-CN', scheme: 'dark', width: 390, title: '界面没有加载出来', again: '重新加载' },
  { language: 'de', scheme: 'dark', width: 320, title: 'Die Oberfläche wurde nicht geladen', again: 'Neu laden' },
] as const;

for (const { language, scheme, width, title, again } of LOOKS) {
  test(`says so instead of staying empty: ${language}, ${scheme}, ${width}px`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width, height: 860 });
    await page.addInitScript((tag) => Object.defineProperty(navigator, 'languages', { value: [tag] }), language);
    await open(page, world, []);
    const broken = await breakOff(page, INTERFACE);
    let loads = 0;
    page.on('load', () => loads++);
    await page.reload();
    await expect(heading(page)).toHaveText(title, { timeout: 25_000 });
    // The first time and two more, each with four tries. It does not go on forever.
    expect(loads).toBe(3);
    expect(broken.asked).toBeGreaterThanOrEqual(12);
    const button = page.getByRole('button', { name: again });
    await expect(button).toBeFocused();
    await expect(page.locator('main')).toContainText(/Failed to fetch .*\/assets\//);
    await check(page, `${ui}-start-${language}-${width}`);
    broken.left = 0;
    await button.click();
    await expect(button).toBeHidden();
    await expect(page.locator('main')).toBeVisible();
  });
}

test('a part that does not come leaves the rest alone', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  repo.write('app.ts', 'export const one = 1;\n');
  repo.commit('first');
  await open(page, world, [repo]);
  const file = page.getByRole('treeitem', { name: 'app.ts' });
  const text = page.locator('.cm-content');

  const editor = /\/assets\/CodeEditor-[^/]*\.js$/;
  const broken = await breakOff(page, editor);
  await file.click();
  const problem = page.getByRole('alert').filter({ hasText: 'This part did not load' });
  await expect(problem).toBeVisible({ timeout: 15_000 });
  await expect(file).toBeVisible();
  await check(page, `${ui}-part-missing`);
  // Still broken, and then not any more.
  await problem.getByRole('button', { name: 'Try again' }).click();
  await expect(problem).toBeHidden();
  await expect(problem).toBeVisible({ timeout: 15_000 });
  broken.left = 1;
  await problem.getByRole('button', { name: 'Try again' }).click();
  await expect(text).toContainText('export const one');
  await expect(problem).toBeHidden();
});

test('preview, editor and terminal come by themselves after one break', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('guide.md', '# Guide\n\nOld words.\n');
  repo.commit('first');
  repo.write('guide.md', '# Guide\n\nNew words.\n');
  await open(page, world, [repo]);
  const parts = [];
  for (const name of ['Markdown', 'CodeEditor', 'Screen']) {
    parts.push(await breakOff(page, new RegExp(`/assets/${name}-[^/]*\\.js$`), 1));
  }
  await page.reload();
  await expect(page.locator('.md-cell--after mark')).toHaveText('New');
  await page.getByRole('treeitem', { name: /guide\.md/ }).click();
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await page.locator('.cm-content').click();
  await page.keyboard.type('Typed');
  // The terminal does not come at first, and the text above stays.
  await page.keyboard.press('Control+`');
  await expect(page.locator('.terminal .xterm')).toBeVisible();
  await expect(page.locator('.cm-content')).toContainText('Typed');
  expect(parts.map(({ asked }) => asked)).toEqual([2, 2, 2]);
  await expect(page.getByRole('alert')).toHaveCount(0);
});

test('helpers in the background come back, too', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('long.js', 'const value = 1; // a line\n');
  writeFileSync(join(repo.path, 'offer.pdf'), pdf(['Cover', 'Price: 100']));
  repo.commit('first');
  repo.write('long.js', 'const value = 1; // a line with colours\n'.repeat(1500));
  await open(page, world, [repo]);
  const colours = await breakOff(page, /highlightWorker-[^/]*\.js$/, 1);
  await page.reload();
  await expect(page.locator('.diff .code-comment').first()).toBeVisible({ timeout: 15_000 });
  expect(colours.asked).toBe(2);

  repo.write('long.js', 'const value = 1; // a line\n');
  writeFileSync(join(repo.path, 'offer.pdf'), pdf(['Cover', 'Price: 120']));
  const workers: string[] = [];
  page.on('worker', (worker) => workers.push(worker.url()));
  const viewer = await breakOff(page, /pdf\.worker[^/]*\.mjs$/, 1);
  await page.reload();
  await expect(page.getByAltText('offer.pdf after the change').first()).toBeVisible({ timeout: 15_000 });
  expect(viewer.asked).toBe(2);
  // Beside the window, and not in it.
  expect(workers.some((address) => address.includes('pdf.worker'))).toBe(true);
});
