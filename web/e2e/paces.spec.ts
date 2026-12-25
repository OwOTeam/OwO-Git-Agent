import type { Page } from '@playwright/test';
import { LOOKS } from './atWork';
import { check, colourOf, movedMeanwhile } from './checks';
import { mistakes } from './client';
import { account, ALARM, CALM, EMPTY, limits, line, NEW, OLD, OTHER, paces, PRESSING, teller, TIGHT, TIME, WEEKLY } from './limits';
import { call, expect, open, openView, test } from './world';
import { desks, showDesks } from './workshop';

const tag = '.tag, .badge';

/** As if no alarm had been told yet. */
async function tellAgain(page: Page) {
  await page.evaluate(() => localStorage.removeItem('owo-pace-told'));
  await page.reload();
}

test('as long as all is well, it is one line that opens and closes by hand', async ({ page, world }) => {
  limits(world, { claude: [CALM], codex: [OTHER] });
  await desks(page, world);
  await expect(line(page)).toContainText('Claude Code');
  await expect(line(page)).toContainText('5 hours: 36% used');
  await expect(line(page)).toContainText(new RegExp(`about \\d\\d% at ${TIME}`));
  await expect(line(page)).toContainText('5 hours: 24% used');
  await expect(line(page).locator(tag)).toHaveText(['Enough', 'Enough']);
  expect(await colourOf(line(page).locator(tag).first())).toBe('green');
  await expect(account(page, 'Codex')).toBeHidden();
  expect((await line(page).boundingBox())!.height).toBeLessThan(60);

  // The keyboard stays where it was used.
  await line(page).focus();
  await page.keyboard.press('Enter');
  await expect(account(page, 'Codex')).toContainText('That is enough.');
  await expect(line(page)).toBeHidden();
  const close = paces(page).getByRole('button', { name: 'Close' });
  await expect(close).toBeFocused();
  await expect(account(page, 'Claude Code').getByRole('img', { name: /^At this speed/ })).toBeVisible();
  // Nothing asks for anything.
  await expect(account(page, 'Claude Code').getByRole('button')).toHaveCount(0);
  await page.keyboard.press('Enter');
  await expect(line(page)).toBeFocused();
  expect(await movedMeanwhile(page, paces(page).locator('.paces__part').first(), '/plans')).toBe(0);
});

test('just enough is yellow, and opens by itself', async ({ page, world }) => {
  limits(world, { claude: [TIGHT], codex: [OTHER] });
  await desks(page, world);
  const claude = account(page, 'Claude Code');
  await expect(claude).toContainText('Just enough');
  await expect(claude).toContainText('Do not start anything new for now.');
  expect(await colourOf(claude.locator(tag))).toBe('yellow');
  // Not an alarm: no countdown, nothing that beats, nothing to press.
  await expect(claude).toContainText('67% used');
  await expect(page.locator('.pace[data-loud]')).toHaveCount(0);
  await expect(page.locator('.pace [data-of=without]')).toHaveCount(0);
  await expect(claude.getByRole('button')).toHaveCount(0);
});

test('an alarm comes from what the program reads, and is quiet once it was seen', async ({ page, world }) => {
  const say = teller(world);
  limits(world, { claude: [{ ...ALARM, read: ALARM.read.slice(0, -1) }] });
  say(66, ALARM.left);
  await desks(page, world);
  const claude = account(page, 'Claude Code');
  await expect(claude).toContainText('Runs out early');
  expect(await colourOf(claude.locator(tag))).toBe('red');
  await expect(claude.locator('.pace__hero')).toHaveText(/^(5|6)\d:\d\d left, 66% used$/);
  await expect(claude).toContainText(new RegExp(`gone at ${TIME}, \\d\\d min before the reset`));
  await expect(claude).toContainText(/about \d\d% less/);
  await expect(claude.locator('[data-of=without]')).toBeVisible();
  // It counts, and only there.
  const before = await claude.locator('.pace__hero strong').innerText();
  await expect(claude.locator('.pace__hero strong')).not.toHaveText(before);
  for (const plan of await call(page, 'GET', '/plans?refresh=false')) expect(mistakes('Plan', plan)).toEqual([]);

  const loud = page.locator('.pace[data-loud]');
  await expect(loud).toHaveCount(1);
  // The row says it already, so there is no message as well.
  await expect(page.getByText(/hours is gone at/)).toHaveCount(0);
  await claude.getByRole('button', { name: 'Got it' }).click();
  await expect(loud).toHaveCount(0);
  await expect(claude.getByRole('button', { name: 'See who uses most' })).toBeFocused();
  await page.reload();
  await expect(claude).toContainText('Runs out early');
  await expect(loud).toHaveCount(0);

  // It gets worse, so it is heard again.
  say(91, ALARM.left);
  await call(page, 'GET', '/plans?refresh=true');
  await page.reload();
  await expect(claude).toContainText('Stop what can wait now');
  await expect(loud).toHaveCount(1);
  await claude.getByRole('button', { name: 'See who uses most' }).click();
  await expect(page.getByRole('dialog').getByRole('tab', { name: 'Usage' })).toHaveAttribute('aria-selected', 'true');
});

test('elsewhere, a message says it once', async ({ page, world }) => {
  limits(world, { claude: [ALARM] });
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  // It can have been told before the page was opened with the project.
  await tellAgain(page);
  const message = page.getByText(new RegExp(`^Claude Code · 5 hours is gone at ${TIME}, \\d\\d min before the reset$`));
  await expect(message).toBeVisible();
  await page.reload();
  await openView(page, 'History');
  await expect(page.getByText('feat: start').first()).toBeVisible();
  await page.waitForTimeout(2_000);
  await expect(message).toHaveCount(0);
});

test('whoever does not want to be warned only sees it', async ({ page, world }) => {
  limits(world, { claude: [ALARM] });
  await desks(page, world);
  await call(page, 'PUT', '/plans/claude', { watched: false, threshold: null });
  await tellAgain(page);
  await expect(line(page)).toContainText('Runs out early');
  await expect(line(page)).toContainText(new RegExp(`gone ${TIME}`));
  await expect(page.locator('.pace[data-loud]')).toHaveCount(0);
  await expect(page.getByText(/hours is gone at/)).toHaveCount(0);
});

test('what cannot be known is neither an alarm nor a promise', async ({ page, world }) => {
  limits(world, { claude: [OLD], codex: [NEW] });
  await desks(page, world);
  await expect(line(page).locator(tag)).toHaveText(['Not clear yet', 'Not clear yet']);
  await line(page).click();
  await expect(account(page, 'Claude Code')).toContainText(new RegExp(`No new numbers since ${TIME}`));
  await expect(account(page, 'Codex')).toContainText('It was reset not long ago.');
  await expect(paces(page)).not.toContainText(/about|enough/i);
});

test('used up counts down to the reset', async ({ page, world }) => {
  limits(world, { claude: [EMPTY] });
  await desks(page, world);
  const claude = account(page, 'Claude Code');
  await expect(claude).toContainText('Used up');
  await expect(claude.locator('.pace__hero')).toContainText(/1 hr (40|3\d) min\s*until it is back/);
  await expect(claude.getByRole('button')).toHaveCount(0);
});

test('the most urgent limit comes first, and the others are one click away', async ({ page, world }) => {
  limits(world, { claude: [CALM, { ...WEEKLY, read: WEEKLY.read.map(([ago, used]) => [ago, Math.round(used * 1.7)]) }] });
  await desks(page, world);
  const claude = account(page, 'Claude Code');
  await expect(claude).toContainText('Runs out early');
  await expect(claude.locator('.pace__hero')).toContainText(/^2\d hr/);
  await claude.getByRole('button', { name: '5 hours', exact: true }).click();
  await expect(claude).toContainText('That is enough.');
  await expect(claude.locator('.pace__hero')).toContainText('36%');
});

test('nothing is asked until the user wants it', async ({ page, world }) => {
  const say = teller(world);
  say(20, 200);
  await desks(page, world);
  await expect(paces(page)).toContainText('were not read yet');
  await paces(page).getByRole('button', { name: 'Read now' }).click();
  await expect(line(page)).toContainText('5 hours: 20% used');
  await expect(line(page)).toContainText('Not clear yet');
});

test('without motion it says the same, and nothing beats', async ({ page, world }) => {
  limits(world, { claude: [PRESSING], codex: [OTHER] });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await desks(page, world);
  const claude = account(page, 'Claude Code');
  await expect(claude).toContainText('Runs out early');
  await expect(claude.locator('.pace__hero')).toContainText(/^\d+:\d\d/);
  expect(await claude.evaluate((element) => element.getAnimations({ subtree: true }).filter((one) => one.playState === 'running').length)).toBe(0);
});

const SCENES = {
  calm: { claude: [CALM, WEEKLY], codex: [OTHER] },
  open: { claude: [CALM, WEEKLY], codex: [OTHER] },
  tight: { claude: [TIGHT, WEEKLY], codex: [OTHER] },
  // Three limits, as Claude Code has them.
  alarm: { claude: [ALARM, WEEKLY, { ...WEEKLY, scope: 'Opus' }], codex: [OTHER] },
  both: { claude: [PRESSING], codex: [EMPTY] },
  unclear: { claude: [OLD], codex: [NEW] },
};

for (const { language, scheme, width } of [...LOOKS, { language: 'zh-CN', scheme: 'light', width: 390 }] as const) {
  test(`the row fits in ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    test.slow();
    limits(world, SCENES.calm);
    await page.emulateMedia({ colorScheme: scheme });
    await desks(page, world, language);
    for (const [name, scene] of Object.entries(SCENES)) {
      if (name !== 'calm' && name !== 'open') {
        await page.setViewportSize({ width: 1360, height: 860 });
        limits(world, scene);
        await page.goto(await world.startAgain());
        await showDesks(page, language);
      }
      await page.setViewportSize({ width, height: 860 });
      if (name === 'open' || name === 'unclear') await line(page).click();
      await expect(name === 'calm' ? line(page) : account(page, 'Codex')).toBeVisible();
      await check(page, `paces-${name}-${ui}-${language}-${scheme}-${width}`);
    }
  });
}
