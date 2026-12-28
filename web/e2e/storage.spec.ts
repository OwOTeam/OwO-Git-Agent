import { rmSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { call, expect, open, test, type World } from './world';

const dialog = (page: Page) => page.getByRole('dialog').last();

/** Text that no disk can make smaller. */
const noise = (size: number) => {
  let state = 7;
  return Array.from({ length: size }, () => {
    state = (state * 48_271) % 2_147_483_647;
    return String.fromCharCode(97 + (state % 26));
  }).join('');
};

function project(world: World) {
  const repo = world.repo('shop');
  repo.write('.gitignore', 'target/\nnode_modules/\n');
  repo.write('src/menu.ts', noise(70_000));
  repo.write('src/prices.ts', noise(30_000));
  repo.write('docs/a-very-long-name-for-a-document-that-nobody-wants-to-shorten.md', noise(20_000));
  repo.commit('feat: start');
  repo.write('target/debug/shop', noise(900_000));
  repo.write('target/debug/deps/libshop.rlib', noise(400_000));
  repo.write('target/release/shop', noise(260_000));
  for (let at = 0; at < 60; at += 1) repo.write(`node_modules/package-${at}/index.js`, noise(3000 + at * 100));
  repo.write('notes.txt', noise(50_000));
  const beside = join(repo.path, '../beside');
  repo.git('worktree', 'add', '-q', '-b', 'topic', beside);
  return repo;
}

async function openStorage(page: Page) {
  await page.getByRole('button', { name: /^shop/ }).first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Disk usage' }).click();
}

test('shows what takes up the space, and looks into folders', async ({ page, world, ui }) => {
  const repo = project(world);
  await open(page, world, [repo]);
  const added = page.locator('.change-part .kind').filter({ hasText: 'U' }).first();
  await expect(added).toBeVisible();
  const green = await added.evaluate((mark) => getComputedStyle(mark).color);
  await openStorage(page);
  const window = dialog(page);
  await expect(window).toContainText('of the disk');
  await expect(window).toContainText('Ignored files');
  await expect(window.locator('.strip-key[data-of=new]').first()).toHaveCSS('background-color', green);
  await expect(window.locator('.strip > [data-of=new]').first()).toHaveCSS('background-color', green);
  const list = window.getByRole('list', { name: 'Where it goes' });
  await expect(list.getByRole('listitem').first()).toContainText('target');
  await expect(window.getByRole('list', { name: 'Largest files' }).getByRole('listitem').first()).toContainText(
    'target/debug/shop',
  );
  await expect(window.getByRole('list', { name: 'Other worktrees' })).toContainText('beside');
  await check(page, `${ui}-storage`);

  // The chart answers to the pointer, and the list to the keyboard.
  const chart = window.getByRole('img', { name: /Sizes inside shop/ });
  const target = chart.locator('.treemap__cell', { hasText: 'target' });
  await target.hover();
  await expect(chart.locator('.bars__tip')).toContainText('Ignored files');
  await target.click();
  await expect(list.getByRole('listitem').first()).toContainText('debug');
  await list.getByRole('button', { name: 'debug' }).press('Enter');
  await expect(list.getByRole('listitem').first()).toContainText('shop');
  await expect(list).toContainText('deps');
  const way = window.getByRole('navigation', { name: 'Current folder' });
  await expect(way.locator('[aria-current]')).toHaveText('debug');
  await settled(page);
  await check(page, `${ui}-storage-inside`);
  await way.getByRole('button', { name: 'shop' }).click();
  await expect(list.getByRole('listitem').first()).toContainText('target');

  // It only looks, and counts again when asked to.
  expect(repo.read('notes.txt')).toHaveLength(50_000);
  rmSync(join(repo.path, 'target'), { recursive: true });
  await window.getByRole('button', { name: 'Count again' }).click();
  await expect(list.getByRole('listitem').first()).not.toContainText('target');
});

test('a folder that cannot be counted says so', async ({ page, world }) => {
  const repo = project(world);
  await open(page, world, [repo]);
  await page.route('**/storage', (route) =>
    route.fulfill({ status: 500, json: { error: { code: 1001, name: 'io', message: 'disk', request_id: 'x' } } }),
  );
  await openStorage(page);
  await expect(dialog(page).getByRole('alert')).toBeVisible();
  await page.unroute('**/storage');
  await dialog(page).getByRole('button', { name: 'Try again' }).click();
  await expect(dialog(page)).toContainText('of the disk');
});

const LOOKS = [
  { language: 'zh-CN', scheme: 'dark', width: 1360, menu: '占用空间' },
  { language: 'zh-CN', scheme: 'light', width: 1024, menu: '占用空间' },
  { language: 'de', scheme: 'light', width: 390, menu: 'Speicherplatz' },
  { language: 'de', scheme: 'dark', width: 320, menu: 'Speicherplatz' },
] as const;

for (const { language, scheme, width, menu } of LOOKS) {
  test(`the storage window looks right: ${language}, ${scheme}, ${width}px`, async ({ page, world, ui }) => {
    const repo = project(world);
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width, height: 860 });
    await open(page, world, [repo]);
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language });
    await page.reload();
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    const row = page.getByRole('button', { name: /^shop/ }).first();
    if (await row.isHidden()) await page.getByRole('button', { name: /^(显示项目列表|Projekte anzeigen)$/ }).click();
    await row.click({ button: 'right' });
    await page.getByRole('menuitem', { name: menu }).click();
    await expect(page.locator('.treemap__cell').first()).toBeVisible();
    await check(page, `${ui}-storage-${language}-${width}`);
    await page.locator('.storage__end').scrollIntoViewIfNeeded();
    await check(page, `${ui}-storage-${language}-${width}-end`);
  });
}
