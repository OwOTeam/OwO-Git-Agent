import type { Page } from '@playwright/test';
import { stepCount } from '../src/lib/film';
import { BASIC, EXTRA } from '../src/logic/chapters';
import { check, checkPlaces, tooPale } from './checks';
import { call, expect, open, openView, test, type World } from './world';

const film = (page: Page) => page.getByRole('dialog', { name: 'Introduction', exact: true });
const scene = (page: Page) => page.locator('.film-scene');
const main = (page: Page) => page.locator('.film-buttons [data-focus] button');

/** How far a step is when it has come to its end, by chapter. */
const endOf = (chapter: string, step: number) => {
  const { steps } = [...BASIC, ...EXTRA].find(({ id }) => id === chapter)!;
  return `${step} ${steps[step]!.length - 1}`;
};

function small(world: World) {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: begin');
  return repo;
}

/** The page of somebody who has never opened the program. */
async function firstStart(page: Page, world: World, setting: object = {}) {
  await open(page, world, []);
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), guide_done: false, ...setting });
  await page.reload();
  await expect(page.locator('.film-hello')).toBeVisible();
}

/** Parts of the picture whose lower end is cut off. */
const cutOff = (page: Page) =>
  page.evaluate(() =>
    [...document.querySelectorAll('.film-scene, .film-window, .film-window__body')]
      .filter((element) => element.scrollHeight > element.clientHeight + 1)
      .map((element) => `${element.className} ${element.clientHeight}/${element.scrollHeight}`),
  );

const LOOKS = [
  { language: 'zh-CN', scheme: 'light', width: 1360 },
  { language: 'de', scheme: 'dark', width: 1360 },
  { language: 'en', scheme: 'dark', width: 860 },
  { language: 'de', scheme: 'light', width: 360 },
  { language: 'zh-CN', scheme: 'dark', width: 320 },
] as const;

for (const { language, scheme, width } of LOOKS) {
  // Without motion every step shows how it ends, and nothing has to be waited for.
  test(`every step has its place: ${language}, ${scheme}, ${width}px`, async ({ page, world, ui }) => {
    test.slow();
    const name = `${ui}-film-${language}-${width}`;
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width, height: 860 });
    await firstStart(page, world, { language, motion: 'off' });
    await expect(page.locator('html')).toHaveAttribute('lang', language);
    await check(page, `${name}-hello`);
    await page.locator('.film-choose button').first().click();
    // The controls are the same at every step.
    await expect(scene(page)).toBeVisible();
    await check(page, `${name}-controls`);

    const through = async (chapters: typeof BASIC | typeof EXTRA) => {
      for (const { id, steps } of chapters) {
        for (const [at, step] of steps.entries()) {
          await expect(scene(page)).toHaveAttribute('data-scene', id);
          await expect(scene(page)).toHaveAttribute('data-beat', `${at} ${step.length - 1}`);
          await checkPlaces(page, `${name}-${id}-${at + 1}`);
          expect(await cutOff(page), `${id} ${at + 1}`).toEqual([]);
          // The picture is `inert`, and axe would not look at it. Once in light and once in dark is enough.
          if (width === 1360) {
            await scene(page).evaluate((picture) => {
              picture.removeAttribute('inert');
              picture.removeAttribute('aria-hidden');
            });
            expect(await tooPale(page, '.film-scene'), `${id} ${at + 1}`).toEqual([]);
          }
          await main(page).click();
        }
      }
      await expect(page.locator('.film-more')).toBeVisible();
    };
    await through(BASIC);
    await checkPlaces(page, `${name}-more`);
    const choices = page.locator('.film-more li input');
    for (const choice of await choices.all()) await choice.check();
    await check(page, `${name}-more-all`);
    await page.locator('.film-more footer button').last().click();
    await through(EXTRA);
    // Now they are marked as seen.
    await checkPlaces(page, `${name}-more-seen`);
  });
}

test('in a narrow window the whole name is seen', async ({ page, world, ui }) => {
  await page.setViewportSize({ width: 600, height: 860 });
  await firstStart(page, world, { language: 'de', motion: 'off' });
  await page.locator('.film-choose button').first().click();
  await expect(scene(page)).toBeVisible();
  const name = page.locator('.film-head strong');
  await expect(name).toHaveText('OwO! Git Agent (Community)');
  expect(await name.evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(0);
  await check(page, `${ui}-film-de-600`);
});

test('with text twice as large nothing is cut off', async ({ page, world, ui }) => {
  await firstStart(page, world, { language: 'de', motion: 'off' });
  await page.evaluate(() => {
    document.documentElement.style.fontSize = '200%';
  });
  await check(page, `${ui}-film-large-hello`);
  await page.locator('.film-choose button').first().click();
  await expect(scene(page)).toBeVisible();
  await page.locator('.film-bar button').nth(1).click();
  await expect(scene(page)).toHaveAttribute('data-scene', 'commit');
  await check(page, `${ui}-film-large-commit-1`);
  expect(await cutOff(page)).toEqual([]);
  await main(page).click();
  await expect(scene(page)).toHaveAttribute('data-beat', endOf('commit', 1));
  await checkPlaces(page, `${ui}-film-large-commit-2`);
  expect(await cutOff(page)).toEqual([]);
});

/** Where the pointer goes, by chapter, step and moment. */
const POINTS = Object.fromEntries(
  [...BASIC, ...EXTRA].flatMap(({ id, steps }) =>
    steps.flatMap((step, at) => step.flatMap((beat, moment) => ('point' in beat ? [[`${id} ${at} ${moment}`, beat.point]] : []))),
  ),
) as Record<string, string>;

for (const width of [1360, 360]) {
  test(`it plays by itself and points at what is there: ${width}px`, async ({ page, world }) => {
    test.slow();
    await page.setViewportSize({ width, height: 860 });
    // More than two minutes, but not of those who wait for the test.
    await firstStart(page, world);
    const time = Date.now();
    await page.clock.install({ time });
    await page.clock.pauseAt(time + 60_000);
    await page.getByRole('button', { name: 'Watch it, about' }).click();
    const pointed = new Set<string>();
    const play = async () => {
      for (let round = 0; round < 700; round++) {
        if (await page.locator('.film-more').isVisible()) return;
        const now = await page.evaluate((points) => {
          const picture = document.querySelector<HTMLElement>('.film-scene');
          if (!picture) return null;
          const moment = `${picture.dataset.scene} ${picture.dataset.beat}`;
          const point = points[moment];
          const target = point ? picture.querySelector(`[data-at="${point}"], [data-key="${point}"]`) : null;
          return { moment, isPointed: point !== undefined, isThere: target?.checkVisibility() ?? false };
        }, POINTS);
        if (now?.isPointed) {
          expect(now.isThere, now.moment).toBe(true);
          pointed.add(now.moment);
        }
        // A scene is loaded in real time, and the clock of the page does not wait for it.
        if (!now) await page.waitForTimeout(50);
        await page.clock.runFor(now ? 200 : 20);
      }
      throw new Error('it did not come to its end');
    };
    await play();
    await page.getByRole('button', { name: 'All', exact: true }).click();
    await page.getByRole('button', { name: /^Watch \d parts/ }).click();
    await play();
    expect([...pointed].sort()).toEqual(Object.keys(POINTS).sort());
    await expect(page.locator('.film-more').getByText('Seen', { exact: true })).toHaveCount(EXTRA.length);
  });
}

test('it can be stopped, gone through by hand, and continued later', async ({ page, world }) => {
  await page.clock.install();
  await firstStart(page, world);
  await page.getByRole('button', { name: 'Watch it, about' }).click();
  const place = page.locator('.film-rest');
  await expect(place).toHaveText(/^About \d+ sec left$/);
  const beat = () => scene(page).getAttribute('data-beat');

  // The button has the focus, so the space bar stops it.
  await expect(page.getByRole('button', { name: 'Pause' })).toBeFocused();
  await page.keyboard.press('Space');
  await expect(page.getByRole('button', { name: 'Play', exact: true })).toBeFocused();
  const stoppedAt = await beat();
  await page.clock.runFor(8_000);
  expect(await beat()).toBe(stoppedAt);
  await page.keyboard.press('Space');
  await page.clock.runFor(1_500);
  await expect.poll(beat).not.toBe(stoppedAt);

  // Somebody works in another window: it waits, and begins the sentence again.
  await page.evaluate(() => dispatchEvent(new Event('blur')));
  await expect(page.getByRole('button', { name: 'Play', exact: true })).toBeVisible();
  const away = await beat();
  await page.clock.runFor(8_000);
  expect(await beat()).toBe(away);
  await page.evaluate(() => dispatchEvent(new Event('focus')));
  await expect(page.getByRole('button', { name: 'Pause' })).toBeVisible();
  await expect.poll(beat).toBe('0 0');

  // By hand it stays at the end of a step.
  await page.keyboard.press('ArrowRight');
  await expect(place).toHaveText(`Step 2 of ${stepCount(BASIC)}`);
  await page.clock.runFor(15_000);
  await expect(place).toHaveText(`Step 2 of ${stepCount(BASIC)}`);
  await page.keyboard.press('ArrowLeft');
  await expect(place).toHaveText(`Step 1 of ${stepCount(BASIC)}`);
  await expect(page.getByRole('button', { name: 'Back', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(place).toHaveText(/left$/);

  // Without a project, adding one comes next. It says where one can go on.
  await page.getByRole('button', { name: 'Merge', exact: true }).click();
  await expect(scene(page)).toHaveAttribute('data-scene', 'merge');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog', { name: 'Add your projects' })).toContainText('The introduction stopped at “Merge”.');
  await page.reload();
  await expect(page.getByRole('button', { name: 'Go on: Merge' })).toBeFocused();
  await expect(page.getByRole('button', { name: 'From the start' })).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(scene(page)).toHaveAttribute('data-scene', 'merge');
});

test('a click on the picture stops it, but not the click that brings the window back', async ({ page, world }) => {
  await page.clock.install();
  await firstStart(page, world);
  await page.getByRole('button', { name: 'Watch it, about' }).click();
  const [pause, play] = ['Pause', 'Play'].map((name) => page.getByRole('button', { name, exact: true }));
  await expect(pause!).toBeVisible();
  await page.evaluate(() => dispatchEvent(new Event('blur')));
  await expect(play!).toBeVisible();
  await page.evaluate(async () => {
    const picture = document.querySelector<HTMLElement>('.film-stage')!;
    dispatchEvent(new Event('focus'));
    await new Promise(requestAnimationFrame);
    picture.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
    picture.click();
  });
  await page.clock.runFor(500);
  await expect(pause!).toBeVisible();
  // The next one is meant.
  await page.locator('.film-stage').click();
  await expect(play!).toBeVisible();
});

test('the pointer of a step does not stay over the next one', async ({ page, world }) => {
  await page.clock.install();
  await firstStart(page, world);
  await page.getByRole('button', { name: 'Watch it, about' }).click();
  const pointer = page.locator('.film-pointer');
  await page.clock.runFor(1_300);
  await expect(pointer).toHaveCSS('opacity', '1');
  await film(page).getByRole('button', { name: 'Commit', exact: true }).click();
  await expect(scene(page)).toHaveAttribute('data-scene', 'commit');
  await expect(pointer).toHaveCSS('opacity', '0', { timeout: 500 });
});

test('another interface opens the first page again, with the focus on its main button', async ({ page, world, ui }) => {
  await firstStart(page, world);
  const watch = page.getByRole('button', { name: 'Watch it, about' });
  await expect(watch).toBeFocused();
  const other = ui === 'glass' ? 'classic' : 'glass';
  await page.locator('.film-panel').getByText(other === 'glass' ? 'Glass' : 'Classic', { exact: true }).click();
  await expect(page.locator('html')).toHaveAttribute('data-interface', other);
  await expect(watch).toBeFocused();
});

test('without motion it goes from picture to picture', async ({ page, world }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await firstStart(page, world);
  await expect(page.getByText('Motion is off, so you go step by step.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Watch it' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Step by step' }).click();
  await expect(main(page)).toHaveText('Next');
  await expect(page.getByRole('button', { name: 'Play', exact: true })).toHaveCount(0);
  await expect(page.locator('.film-pointer')).toHaveCount(0);
  await expect(scene(page)).toHaveAttribute('data-beat', endOf('projects', 0));
});

test('the settings have every chapter, and one goes back there', async ({ page, world, ui }) => {
  await open(page, world, [small(world)]);
  await page.keyboard.press('Control+,');
  const group = page.locator('.guide-again');
  await expect(group.getByRole('button', { name: /^Watch only/ })).toHaveCount(BASIC.length + EXTRA.length);
  await group.scrollIntoViewIfNeeded();
  await check(page, `${ui}-film-settings`);
  await group.getByRole('button', { name: 'Watch only “Undo”' }).click();
  await expect(scene(page)).toHaveAttribute('data-scene', 'undo');
  await page.getByRole('button', { name: 'Next', exact: true }).click();
  await expect(film(page)).toHaveCount(0);
  await expect(group.getByRole('button', { name: 'Watch only “Undo”, Seen' })).toBeVisible();

  // Opened a second time, everything is loaded already. The space bar still means the film.
  await group.getByRole('button', { name: 'Start the introduction' }).click();
  await expect(main(page)).toBeFocused();
  await expect(main(page)).toHaveText('Pause');
  await page.keyboard.press('Space');
  await expect(main(page)).toHaveText('Play');
  await film(page).getByRole('button', { name: 'Merge', exact: true }).click();
  await film(page).getByRole('button', { name: 'Close', exact: true }).click();
  await expect(group.getByRole('button', { name: 'Go on: Merge' })).toBeVisible();
  await check(page, `${ui}-film-settings-stopped`);

  await group.getByRole('button', { name: 'Show me around' }).click();
  await page.getByRole('dialog', { name: 'Tour' }).getByRole('button', { name: 'Skip the tour' }).click();
  await expect(group).toBeVisible();
});

test('without motion, nothing in a finished picture keeps turning', async ({ page, world }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await open(page, world, [small(world)]);
  await page.keyboard.press('Control+,');
  await page.getByRole('button', { name: 'Watch only “Tasks for agents”' }).click();
  await expect(scene(page)).toHaveAttribute('data-beat', endOf('tasks', 0));
  await expect(scene(page).locator('[data-at=begin]')).toHaveAttribute('title', 'Start task');
  // It is only a picture, so nothing in it has a role.
  for (const name of ['Board', 'Tasks']) await expect(scene(page).locator('button[aria-pressed=true]').filter({ hasText: name })).toHaveCount(1);
  const turning = () =>
    scene(page).evaluate(
      (picture) =>
        picture
          .getAnimations({ subtree: true })
          .filter((one) => one.playState === 'running' && one.effect?.getTiming().iterations === Infinity).length,
    );
  await expect.poll(turning).toBe(0);
  await main(page).click();
  await expect(scene(page)).toHaveAttribute('data-beat', endOf('tasks', 1));
  await expect(scene(page).locator('[data-at=agree] button')).toHaveText('Accept result');
  await expect(scene(page).locator('button').filter({ hasText: 'Take back' })).toBeVisible();
});

test('on a phone the tour goes back to a view behind "More"', async ({ page, world }) => {
  await page.setViewportSize({ width: 390, height: 860 });
  await open(page, world, [small(world)]);
  await openView(page, 'Board');
  const current = page.locator('.more-views > button');
  await expect(current).toHaveAttribute('data-current', 'board');
  await page.keyboard.press('Control+,');
  await page.locator('.guide-again').getByRole('button', { name: 'Show me around' }).click();
  const tour = page.getByRole('dialog', { name: 'Tour' });
  const heading = tour.getByRole('heading', { level: 2 });
  const next = tour.getByRole('button', { name: 'Next' });
  await expect(heading).toBeVisible();
  for (let title = await heading.innerText(); title !== 'Changes'; title = await heading.innerText()) {
    await next.click();
    await expect(heading).not.toHaveText(title);
  }
  await expect(current).not.toHaveAttribute('data-current', 'board');
  for (const name of ['History', 'Branches and backups', 'Board']) {
    await next.click();
    await expect(heading).toHaveText(name);
  }
  await tour.getByRole('button', { name: 'Back' }).click();
  await expect(current).not.toHaveAttribute('data-current', 'board');
  await tour.getByRole('button', { name: 'Skip the tour' }).click();
  await expect(current).toHaveAttribute('data-current', 'board');
});

test.describe('for those who know the program', () => {
  test.use({ tellsGuide: true });

  test('one message says that there is a new guide, or the window after an update', async ({ page, world, ui }) => {
    await open(page, world, [small(world)]);
    const news = page.locator('.toast, .notice').filter({ hasText: 'The introduction now plays by itself.' });
    const forget = () => page.evaluate(() => localStorage.removeItem('owo-guide'));
    // This window has never seen the program, so nothing is new in it, not even the next time.
    const version = () => page.evaluate(() => localStorage.getItem('owo-last-version'));
    await expect.poll(version).not.toBeNull();
    await page.reload();
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('shop');
    await expect(news).toHaveCount(0);
    // Now it was open here before, and nobody has said anything about the guide.
    await forget();
    await page.reload();
    await expect(news).toBeVisible();
    await check(page, `${ui}-film-news`);
    await news.getByRole('button', { name: 'Watch it', exact: true }).click();
    await expect(scene(page)).toHaveAttribute('data-scene', 'projects');
    await page.keyboard.press('Escape');
    await expect(film(page)).toHaveCount(0);
    await page.reload();
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('shop');
    await expect(news).toHaveCount(0);

    await forget();
    await page.evaluate(() => localStorage.setItem('owo-last-version', '0.9.0'));
    await page.reload();
    const done = page.getByRole('dialog', { name: 'The update worked!' });
    await expect(done).toBeVisible();
    await check(page, `${ui}-film-updated`);
    await expect(news).toHaveCount(0);
    await done.getByRole('button', { name: 'Watch the new introduction' }).click();
    await expect(done).toHaveCount(0);
    await expect(scene(page)).toHaveAttribute('data-scene', 'projects');
  });
});
