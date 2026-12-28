import type { Page } from '@playwright/test';
import { check } from './checks';
import { contexts, drawn, lendGraphics, makeSlower, SOFTWARE, still } from './graphics';
import { showOffices } from './offices';
import { back, desk, desks, dismissQuota, needs, showDesks, workshop } from './workshop';
import { expect, open, openView, test, type World } from './world';

test.use({ launchOptions: SOFTWARE });

const canvas = (page: Page) => page.locator('.solid canvas');
const office = (page: Page) => page.getByRole('application', { name: 'Office in 3D' });
const choose = (page: Page, name: '3D' | 'Flat') => page.getByRole('button', { name, exact: true }).click();
/** Loads the page again. It begins with the changes. */
const again = async (page: Page) => {
  await page.reload();
  await openView(page, 'Board');
};
const plates = (page: Page) => page.locator('.plate[data-placed]:not([data-away])');
const goTo = (page: Page, seconds: number) =>
  page.getByRole('slider', { name: 'Which moment to show' }).evaluate((element: HTMLInputElement, at) => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(element, `${at}`);
    element.dispatchEvent(new Event('input', { bubbles: true }));
  }, seconds);

/** Name, state and number of every desk that is shown. */
const said = (page: Page) =>
  page.getByRole('article').evaluateAll((all) =>
    Object.fromEntries(all.map((one) => [one.querySelector('h3 button')!.textContent, [one.querySelector('.tag, .badge')!.textContent, one.querySelector('.desk-number')?.textContent ?? null]])),
  );

/** Pairs of names that cover each other, or the words in the corners of the picture. */
const covering = (page: Page) =>
  plates(page).evaluateAll((all) => {
    const corners = [...document.querySelectorAll('[data-over]')];
    const boxes = [...all, ...corners].map((one) => [one.textContent!.slice(0, 30), one.getBoundingClientRect()] as const);
    return boxes.flatMap(([name, a], at) =>
      boxes.slice(at + 1).flatMap(([other, b]) => (a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1 ? [`${name} on ${other}`] : [])),
    );
  });

test.describe('with graphics', () => {
  test.beforeEach(({ page }) => lendGraphics(page));

  test('both views say the same, and the choice is remembered', async ({ page, world }) => {
    await desks(page, world, 'en', null);
    // Whoever has never chosen sees the office first.
    await expect(canvas(page)).toBeVisible();
    await expect(page.getByRole('article')).toHaveCount(8);
    // One team needs no signs.
    await expect(page.locator('.plate--sign')).toHaveCount(0);
    const solid = await said(page);
    await choose(page, 'Flat');
    await expect(canvas(page)).toHaveCount(0);
    await expect(page.getByRole('article')).toHaveCount(7);
    const flat = await said(page);
    expect(solid).toMatchObject(flat);
    // Among many only how they are, but the one that leads keeps the rest.
    await expect(desk(page, 'Print a note').locator('.desk__doing, .desk__facts').filter({ visible: true })).toHaveCount(0);
    await expect(desk(page, 'Notepad 2.0').locator('.desk__doing')).toBeVisible();
    expect(flat['Icons for the places']).toEqual(['Waiting for your answer', '1']);

    await again(page);
    await expect(desk(page, 'Notepad 2.0')).toBeVisible();
    await expect(canvas(page)).toHaveCount(0);
    await choose(page, '3D');
    await expect(canvas(page)).toBeVisible();
    // The same moment of the past, too.
    await goTo(page, back(100));
    await expect(desk(page, 'Repair a typing error')).toContainText('Not here yet');
    const past = await said(page);
    await choose(page, 'Flat');
    expect(past).toMatchObject(await said(page));
  });

  test('the names are buttons, for the keyboard as well', async ({ page, world }) => {
    // Without a graphics card, the processor would draw all the time.
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await desks(page, world, 'en', 'solid');
    const button = desk(page, 'Print a note').getByRole('button');
    await expect(button).toHaveAccessibleDescription(/Failed.*“Test the printing” failed.*2 of 4 steps done.*1 failed/);
    await button.focus();
    await page.keyboard.press('Enter');
    const card = page.getByRole('dialog', { name: 'Print a note' });
    await expect(card).toBeFocused();
    // Turning the office does not close the card.
    await office(page).focus();
    await page.keyboard.press('ArrowLeft');
    await expect(card).toBeVisible();
    await card.focus();
    await page.keyboard.press('Escape');
    await expect(card).toHaveCount(0);
    await expect(button).toBeFocused();
    await dismissQuota(page);
    await needs(page).getByRole('button').click();
    await expect(page.getByRole('dialog', { name: 'Icons for the places' })).toBeVisible();
  });

  test('a click on somebody opens the desk, and one on the floor closes it', async ({ page, world }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await desks(page, world, 'en', 'solid');
    await still(page);
    const name = (await desk(page, 'Notepad 2.0').boundingBox())!;
    await page.mouse.click(name.x + name.width / 2, name.y + name.height + 40);
    await expect(page.getByRole('dialog', { name: 'Notepad 2.0' })).toBeVisible();
    const box = (await office(page).boundingBox())!;
    await page.mouse.click(box.x + box.width - 14, box.y + 12);
    await expect(page.getByRole('dialog')).toHaveCount(0);
  });

  test('all teams share one office, and a sign leads to its area', async ({ page, world, ui }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await showOffices(page, world);
    await expect(page.getByRole('article')).toHaveCount(14);
    const sign = page.locator('[data-sign="area phones"]').getByRole('button', { name: 'Notepad for phones' });
    await sign.click();
    await expect(sign).toHaveAttribute('aria-pressed', 'true');
    // Near enough for the second line.
    await expect(desk(page, 'Small screens').getByText('Editing')).toBeVisible();
    await still(page);
    if (process.env.SCREENSHOTS) await page.screenshot({ path: `${process.env.SCREENSHOTS}/desks-solid-area-${ui}.png` });
    await sign.click();
    await expect(sign).toHaveAttribute('aria-pressed', 'false');

    // A team that rests has a room, with all that the flat view says about it.
    const room = page.locator('[data-sign="room archive"]');
    await expect(room).toContainText('2 desks');
    await expect(room).toContainText('Done');
    await room.getByRole('button').click();
    await expect(desk(page, 'Old formats')).toBeVisible();
    await expect(page.getByRole('article')).toHaveCount(16);
    const { calls, triangles } = await drawn(page);
    expect(calls).toBeLessThanOrEqual(150);
    expect(triangles).toBeLessThanOrEqual(150_000);
  });

  test('among many only the state is left of a name, which unfolds for whoever points at it', async ({ page, world, ui }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await showOffices(page, world, 'en', 'solid', true);
    await still(page);
    expect(await covering(page)).toEqual([]);
    const names = page.locator('.plate[data-desk]:not([data-away])');
    await expect(names.first()).toBeVisible();
    const longest = await names.evaluateAll((all) => Math.max(...all.map((one) => one.getBoundingClientRect().width)));
    expect(longest).toBeLessThan(110);
    await expect(names.locator('.plate__doing').filter({ visible: true })).toHaveCount(0);
    if (process.env.SCREENSHOTS) await page.screenshot({ path: `${process.env.SCREENSHOTS}/desks-solid-full-${ui}.png` });

    const one = names.first();
    const button = one.getByRole('button');
    const widthOf = async () => (await one.boundingBox())!.width;
    const small = await widthOf();
    // Nothing is missing for a screen reader.
    await expect(button).toHaveAccessibleName(/\w{4}/);
    await expect(button).toHaveAccessibleDescription(/Working|Done|Failed|Waiting for your answer/);

    await one.hover();
    await expect.poll(widthOf).toBeGreaterThan(small * 2);
    await still(page);
    // It does not slip away under the mouse.
    expect(await one.evaluate((plate) => plate.matches(':hover'))).toBe(true);
    if (process.env.SCREENSHOTS) await page.screenshot({ path: `${process.env.SCREENSHOTS}/desks-solid-unfolded-${ui}.png` });
    await page.mouse.move(2, 2);
    await expect.poll(widthOf).toBe(small);

    await button.focus();
    await expect.poll(widthOf).toBeGreaterThan(small * 2);
    await still(page);
    const [plate, around] = [(await one.boundingBox())!, (await page.locator('.solid').boundingBox())!];
    expect(plate.x).toBeGreaterThanOrEqual(around.x);
    expect(plate.x + plate.width).toBeLessThanOrEqual(around.x + around.width);
    await page.keyboard.press('Enter');
    await expect(page.getByRole('dialog')).toBeVisible();
  });

  test('the focus is never lost or out of sight', async ({ page, world }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await showOffices(page, world);
    await still(page);
    // Whoever belongs to a team follows its sign.
    const phones = page.getByRole('group', { name: 'Notepad for phones' });
    await expect(phones.getByRole('button')).toHaveCount(4);
    const sign = page.locator('[data-sign="area phones"]').getByRole('button');
    await expect(sign).toHaveAccessibleDescription(/Zoom in here/);
    await sign.focus();
    await page.keyboard.press('Enter');
    await expect(sign).toHaveAttribute('aria-pressed', 'true');
    // The other areas are out of the picture now. With the focus, they come back.
    const website = page.locator('[data-sign="area website"]');
    await expect(website).toHaveAttribute('data-away', '');
    await website.getByRole('button').focus();
    await expect(website).not.toHaveAttribute('data-away', '');
    await expect(sign).toHaveAttribute('aria-pressed', 'false');

    // The door of a room is gone when its team has an area.
    await page.locator('[data-sign="room archive"]').getByRole('button').focus();
    await page.keyboard.press('Enter');
    await expect(page.locator('[data-sign="area archive"]').getByRole('button')).toBeFocused();

    // The flat view comes by itself.
    await office(page).focus();
    await page.setViewportSize({ width: 700, height: 860 });
    await expect(page.getByRole('status').filter({ hasText: '3D needs a wider window' })).toBeVisible();
    await expect(page.locator('.desks__view')).toBeFocused();
  });

  test('nothing is drawn as long as nothing moves', async ({ page, world }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await desks(page, world, 'en', 'solid');
    await still(page);
    const before = await drawn(page);
    await page.waitForTimeout(3_000);
    expect(await drawn(page)).toEqual(before);
    await office(page).focus();
    await page.keyboard.press('ArrowRight');
    await expect.poll(async () => (await drawn(page)).pictures).toBeGreaterThan(before.pictures);
    await still(page);

    // Also with movement, in a moment of the past that stands still.
    await page.emulateMedia({ reducedMotion: 'no-preference' });
    await goTo(page, back(100));
    await still(page);
    const past = await drawn(page);
    await page.waitForTimeout(1_500);
    expect(await drawn(page)).toEqual(past);
  });

  test('leaving it gives everything back', async ({ page, world }) => {
    // The processor has to prepare everything 20 times, which a graphics card does at once.
    test.slow();
    // Without a graphics card, the processor would draw all the time.
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await desks(page, world, 'en', 'solid');
    await expect(canvas(page)).toBeVisible();
    for (let time = 0; time < 20; time++) {
      await choose(page, 'Flat');
      await expect(canvas(page)).toHaveCount(0);
      expect(await contexts(page)).toBe(0);
      await choose(page, '3D');
      await expect(canvas(page)).toHaveCount(1);
    }
    expect(await contexts(page)).toBe(1);
  });

  test('it changes to flat by itself, and says why', async ({ page, world }) => {
    await desks(page, world, 'en', null);
    await expect(canvas(page)).toBeVisible();
    // Too narrow: nobody can choose it then.
    await page.setViewportSize({ width: 700, height: 860 });
    await expect(page.getByText('3D needs a wider window')).toBeVisible();
    await expect(page.getByRole('button', { name: '3D', exact: true })).toHaveCount(0);
    await page.setViewportSize({ width: 1360, height: 860 });
    await expect(canvas(page)).toBeVisible();

    // The graphics card stops.
    await canvas(page).evaluate((one: HTMLCanvasElement) => one.getContext('webgl2')!.getExtension('WEBGL_lose_context')!.loseContext());
    await expect(page.getByText('the graphics card stopped')).toBeVisible();
    await choose(page, '3D');
    await expect(canvas(page)).toBeVisible();
    await page.evaluate(() => localStorage.removeItem('owo-desks-view'));

    // Movement is off. Whoever wants it can have it, without the movement.
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await again(page);
    await expect(page.getByText('because movement is off')).toBeVisible();
    await choose(page, '3D');
    await expect(canvas(page)).toBeVisible();
  });

  test('it gives way when it is too slow', async ({ page, world }) => {
    await desks(page, world, 'en', null);
    await expect(canvas(page)).toBeVisible();
    await makeSlower(page, 90);
    await office(page).focus();
    for (let time = 0; time < 16 && (await canvas(page).count()); time++) await page.keyboard.press(time % 8 < 4 ? 'ArrowLeft' : 'ArrowRight');
    await expect(page.getByText('3D was not smooth here')).toBeVisible();
    await expect(desk(page, 'Notepad 2.0')).toBeVisible();
  });

  test('it gives way when it cannot be loaded', async ({ page, world }) => {
    await page.route(/\/assets\/Solid-[^/]*\.js/, (route) => route.abort());
    await desks(page, world, 'en', null);
    await expect(page.getByText('3D could not be loaded')).toBeVisible({ timeout: 20_000 });
    await expect(desk(page, 'Notepad 2.0')).toBeVisible();
    await page.unroute(/\/assets\/Solid-[^/]*\.js/);
    await choose(page, '3D');
    await expect(canvas(page)).toBeVisible();
  });

  test('somebody new comes in through the door', async ({ page, world, ui }) => {
    const came = back(60);
    await desks(page, world, 'en', 'solid');
    const range = await page.getByRole('slider', { name: 'Which moment to show' }).evaluate(({ min, max }: HTMLInputElement) => Number(max) - Number(min));
    // A moment of the past stands still, so every picture is one of the way in.
    for (const seconds of [0.3, 0.9, 1.5, 2.0]) {
      await goTo(page, came + Math.round((seconds * range) / 35));
      await still(page);
      await expect(desk(page, 'Find what still has the old name')).toBeVisible();
      if (process.env.SCREENSHOTS) await page.locator('.solid').screenshot({ path: `${process.env.SCREENSHOTS}/desks-solid-arrival-${ui}-${seconds.toFixed(1)}.png` });
    }
    // The slider goes from minute to minute.
    await goTo(page, came - 180);
    await expect(desk(page, 'Find what still has the old name')).toContainText('Not here yet');
  });

  const teams = {
    one: desks,
    three: showOffices,
    four: (page: Page, world: World, language: 'zh-CN', view: 'solid') => showOffices(page, world, language, view, true),
  };
  for (const name of ['one', 'three', 'four'] as const) {
    for (const width of [860, 1360, 1920]) {
      for (const scheme of ['light', 'dark'] as const) {
        test(`the office fits, ${name}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
          // Without movement, a picture is always the same.
          await page.emulateMedia({ colorScheme: scheme, reducedMotion: 'reduce' });
          await page.setViewportSize({ width, height: width > 1400 ? 1080 : 860 });
          await teams[name](page, world, 'zh-CN', 'solid');
          if (await page.locator('.desks').evaluate((one) => one.clientWidth >= 800)) {
            await expect(canvas(page)).toBeVisible();
            await expect(plates(page).first()).toBeVisible();
            await still(page);
            expect(await covering(page)).toEqual([]);
          }
          await check(page, `desks-solid-${name}-${ui}-${scheme}-${width}`);
        });
      }
    }
  }
});

test.describe('with a finger', () => {
  test.use({ hasTouch: true });
  test.beforeEach(({ page }) => lendGraphics(page));

  test('the first tap shows a name, and the second opens its desk', async ({ page, world }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await showOffices(page, world);
    await still(page);
    const one = desk(page, 'Small screens');
    const doing = one.locator('.plate__doing');
    const card = page.getByRole('dialog', { name: 'Small screens' });
    await expect(doing).toBeHidden();
    await one.getByRole('button').tap();
    await expect(doing).toBeVisible();
    await expect(card).toHaveCount(0);
    await one.getByRole('button').tap();
    await expect(card).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(card).toHaveCount(0);

    // The same on somebody in the picture. A tap on the floor folds the name again.
    const box = (await office(page).boundingBox())!;
    await page.touchscreen.tap(box.x + box.width - 14, box.y + 12);
    await expect(doing).toBeHidden();
    await still(page);
    const name = (await desk(page, 'Notepad for phones').boundingBox())!;
    const figure = [name.x + name.width / 2, name.y + name.height + 30] as const;
    await page.touchscreen.tap(...figure);
    await expect(desk(page, 'Notepad for phones').locator('.plate__doing')).toBeVisible();
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await page.touchscreen.tap(...figure);
    await expect(page.getByRole('dialog', { name: 'Notepad for phones' })).toBeVisible();
  });
});

test('without graphics it is flat, and says why', async ({ page, world }) => {
  const repo = workshop(world);
  await open(page, world, [repo]);
  await showDesks(page, 'en', 'solid');
  await expect(page.getByText('3D needs a graphics card')).toBeVisible();
  await expect(page.getByRole('button', { name: '3D', exact: true })).toHaveCount(0);
  await expect(canvas(page)).toHaveCount(0);
});
