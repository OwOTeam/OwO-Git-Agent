import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import type { Page } from '@playwright/test';
import { check, settled } from './checks';
import { diagram, film, png, wav } from './samples';
import { call, expect, open, test, type Repo } from './world';

const put = (repo: Repo, file: string, content: string | Buffer) => writeFileSync(`${repo.path}/${file}`, content);
const large = (page: Page) => page.locator('dialog.large-view');
const shown = (page: Page) => large(page).locator('img:not([data-hidden])');
const choose = (page: Page, file: string) =>
  page.getByRole('button', { name: new RegExp(`\\b${file.replace('.', '\\.')}$`) }).first().click();

/** Where the picture is, once it has arrived there. */
async function place(page: Page) {
  await settled(page);
  return (await shown(page).boundingBox())!;
}

test('opens a picture in large, enlarges and moves it', async ({ page, world }) => {
  const repo = world.repo('art');
  put(repo, 'photo.png', png(1600, 1200, [255, 255, 255]));
  repo.commit('feat: photo');
  put(repo, 'photo.png', png(1600, 1200, [220, 40, 40]));
  await page.setViewportSize({ width: 1360, height: 860 });
  await open(page, world, [repo]);
  const picture = page.getByRole('button', { name: 'Enlarge photo.png (After)' });
  await picture.click();
  await expect(large(page).getByRole('heading', { name: 'photo.png' })).toBeFocused();
  await expect(page.getByAltText('photo.png after the change').last()).toBeVisible();
  const whole = await place(page);
  expect(whole.width / whole.height).toBeCloseTo(4 / 3, 1);
  expect(whole.y).toBeGreaterThan(40);

  // The place under the pointer stays there.
  await page.mouse.move(500, 400);
  await page.mouse.wheel(0, -500);
  await expect.poll(async () => (await place(page)).width).toBeGreaterThan(whole.width * 2);
  const near = await place(page);
  const across = (box: typeof whole) => (500 - box.x) / box.width;
  expect(across(near)).toBeCloseTo(across(whole), 1);

  await page.mouse.down();
  await page.mouse.move(560, 430, { steps: 4 });
  await page.mouse.up();
  const moved = await place(page);
  expect(moved.x - near.x).toBeCloseTo(60, 0);
  expect(moved.y - near.y).toBeCloseTo(30, 0);

  // The other version is at the same place and size.
  await large(page).getByRole('button', { name: 'Before', exact: true }).click();
  await expect(shown(page)).toHaveAttribute('alt', 'photo.png before the change');
  expect(await place(page)).toEqual(moved);

  // Double click: all of it, and its own size.
  await page.mouse.dblclick(600, 400);
  expect(await place(page)).toEqual(whole);
  await expect(large(page).getByRole('button', { name: 'Actual size' })).toBeVisible();
  await page.mouse.dblclick(600, 400);
  expect((await place(page)).width).toBeCloseTo(1600, 0);

  await page.keyboard.press('0');
  expect(await place(page)).toEqual(whole);
  await page.keyboard.press('+');
  expect((await place(page)).width).toBeCloseTo(whole.width * 1.25, 0);
  // Wider than the window now, so there is something to move to.
  await page.keyboard.press('+');
  const before = await place(page);
  await page.keyboard.press('ArrowRight');
  expect((await place(page)).x).toBeLessThan(before.x);

  await page.keyboard.press('Escape');
  await expect(large(page)).toHaveCount(0);
  await expect(picture).toBeFocused();
});

test('closes a large picture with a click beside it, but not after dragging', async ({ page, world }) => {
  const repo = world.repo('art');
  put(repo, 'icon.png', png(200, 200, [40, 120, 220]));
  await page.setViewportSize({ width: 1360, height: 860 });
  await open(page, world, [repo]);
  const picture = page.getByRole('button', { name: 'Enlarge icon.png' });
  await picture.focus();
  await page.keyboard.press('Enter');
  const box = await place(page);
  // Not blown up by itself, and there is nothing to compare it with.
  expect(box.width).toBeCloseTo(200, 0);
  await expect(large(page).getByRole('group', { name: 'Version shown' })).toHaveCount(0);

  await page.mouse.click(box.x + 100, box.y + 100);
  await expect(large(page)).toBeVisible();
  await page.mouse.move(box.x - 200, box.y);
  await page.mouse.down();
  await page.mouse.move(box.x - 120, box.y + 40, { steps: 3 });
  await page.mouse.up();
  await expect(large(page)).toBeVisible();

  await page.mouse.click(box.x - 200, box.y);
  await expect(large(page)).toHaveCount(0);
  await expect(picture).toBeFocused();

  await picture.click();
  await large(page).getByRole('button', { name: 'Close' }).click();
  await expect(large(page)).toHaveCount(0);
});

test('enlarges with two fingers', async ({ page, world, browserName }) => {
  test.skip(browserName !== 'chromium');
  const repo = world.repo('art');
  put(repo, 'photo.png', png(1600, 1200, [90, 160, 90]));
  await page.setViewportSize({ width: 1360, height: 860 });
  await open(page, world, [repo]);
  await page.getByRole('button', { name: 'Enlarge photo.png' }).click();
  const whole = await place(page);
  const session = await page.context().newCDPSession(page);
  const touch = (type: string, points: number[][]) =>
    session.send('Input.dispatchTouchEvent', {
      type: type as 'touchStart',
      touchPoints: points.map(([x, y], id) => ({ x: x!, y: y!, id })),
    });
  await touch('touchStart', [[600, 400], [700, 400]]);
  await touch('touchMove', [[550, 400], [750, 400]]);
  await touch('touchMove', [[500, 400], [800, 400]]);
  await touch('touchEnd', []);
  await expect.poll(async () => (await place(page)).width / whole.width).toBeCloseTo(3, 0);
  await expect(large(page)).toBeVisible();
});

test('opens diagrams and the pictures in a text', async ({ page, world }) => {
  const repo = world.repo('docs');
  put(repo, 'plan.drawio', diagram.before);
  put(repo, 'wide.png', png(300, 120, [240, 180, 40]));
  put(repo, 'sign.png', png(20, 20, [40, 40, 40]));
  repo.write('read.md', '# Title\n\n![The plan](wide.png)\n\nA ![sign](sign.png) in a line.\n\n[![Linked](wide.png)](https://example.org)\n');
  await open(page, world, [repo]);
  await choose(page, 'plan.drawio');
  await page.getByRole('button', { name: 'Enlarge plan.drawio' }).click();
  // A drawing stays sharp, so it uses the room there is.
  await expect.poll(async () => (await place(page)).height).toBeGreaterThan(400);
  await page.keyboard.press('Escape');

  await choose(page, 'read.md');
  const picture = page.getByRole('button', { name: 'Enlarge The plan' });
  await picture.focus();
  await page.keyboard.press('Enter');
  await expect(large(page).getByRole('heading', { name: 'The plan' })).toBeVisible();
  expect((await place(page)).width).toBeCloseTo(300, 0);
  await page.keyboard.press('Escape');
  await expect(picture).toBeFocused();
  // Small signs stay part of the text, and a link stays a link.
  await expect(page.getByRole('button', { name: 'Enlarge sign' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Enlarge Linked' })).toHaveCount(0);
  await expect(page.getByRole('link', { name: 'Linked' })).toBeVisible();
});

test('goes on with a film in large, and back again', async ({ page, world }) => {
  const repo = world.repo('media');
  await open(page, world, [repo]);
  put(repo, 'clip.webm', await film(page, 30));
  await page.reload();
  const small = page.locator('.side-by video');
  await expect(page.getByText('64 × 48')).toBeVisible();
  await small.evaluate((video: HTMLVideoElement) => (video.currentTime = 0.6));
  await page.getByRole('button', { name: 'Enlarge', exact: true }).click();
  const player = large(page).locator('video');
  await expect.poll(() => player.evaluate((video: HTMLVideoElement) => video.currentTime)).toBeCloseTo(0.6, 1);
  await player.evaluate((video: HTMLVideoElement) => (video.currentTime = 1.1));
  // A click on the picture belongs to the player, one beside it closes.
  await page.keyboard.press('Escape');
  await expect(large(page)).toHaveCount(0);
  await expect.poll(() => small.evaluate((video: HTMLVideoElement) => video.currentTime)).toBeCloseTo(1.1, 1);
});

test('says why a film cannot be played, and hands it to the system', async ({ page, world, ui }) => {
  test.skip(process.platform !== 'linux', 'Other systems have no stand-in for the player.');
  const repo = world.repo('media');
  put(repo, 'old.mkv', 'no film');
  repo.commit('feat: film');
  put(repo, 'old.mkv', 'no film at all');
  put(repo, 'voice.mp4', wav(440));
  await page.setViewportSize({ width: 1360, height: 860 });
  await open(page, world, [repo]);
  await choose(page, 'old.mkv');
  await expect(page.getByText('The browser does not know its format')).toHaveCount(2);
  // Only the version in the folder is a file that another program can open.
  const outside = page.getByRole('button', { name: 'Open in the system player' });
  await expect(outside).toHaveCount(1);
  await check(page, `${ui}-film-unknown`);
  await outside.click();
  await expect.poll(() => (existsSync(world.opened) ? readFileSync(world.opened, 'utf8') : '')).toBe(`${repo.path}/old.mkv\n`);

  await choose(page, 'voice.mp4');
  await expect(page.getByText('Only the sound can be played here')).toBeVisible();
  await expect(outside).toBeVisible();
});

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360 },
  { language: 'zh-CN', scheme: 'dark', width: 1360 },
  { language: 'de', scheme: 'light', width: 390 },
  { language: 'de', scheme: 'dark', width: 320 },
] as const;

for (const look of LOOKS) {
  test(`a large picture looks right: ${look.language}, ${look.scheme}, ${look.width}px`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: look.scheme });
    await page.setViewportSize({ width: look.width, height: 860 });
    const repo = world.repo('handbook');
    const name = 'a-photo-with-quite-a-long-name-from-the-summer-party.png';
    put(repo, name, png(1200, 800, [255, 255, 255]));
    repo.commit('feat: photo');
    put(repo, name, png(1200, 800, [60, 130, 200]));
    await open(page, world, [repo]);
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language: look.language });
    await page.reload();
    await expect(page.locator('html')).toHaveAttribute('lang', look.language);
    // On a phone, the glass interface starts with the list.
    const picture = page.locator('.sight__open').last();
    await expect(picture).toBeAttached();
    if (!(await picture.isVisible())) await choose(page, name);
    await picture.click();
    await expect(shown(page)).toBeVisible();
    await check(page, `${ui}-large-${look.language}-${look.scheme}-${look.width}-1`);
    for (let step = 0; step < 8; step++) await page.keyboard.press('+');
    await check(page, `${ui}-large-${look.language}-${look.scheme}-${look.width}-2-near`);
  });
}
