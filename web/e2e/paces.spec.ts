import type { Page } from '@playwright/test';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { LOOKS } from './atWork';
import { check, colourOf, movedMeanwhile, settled } from './checks';
import { mistakes } from './client';
import { account, ALARM, AT, CALM, EMPTY, limits, line, NEW, OLD, OTHER, OVER, paces, PRESSING, readAgain, teller, TIGHT, TIME, WEEKLY } from './limits';
import { widths } from './phones';
import { call, expect, open, openView, test } from './world';
import { desks, showDesks } from './workshop';

const tag = '.tag, .badge';
const loud = (page: Page) => page.locator('.pace[data-loud]');
/** The row says "it is gone", and a message names the limit. */
const message = (page: Page) => page.getByText(/hours is gone/);

/** On a busy computer, the message can come before the board is there. That is right, and not what the test asks about. */
async function forgetEarly(page: Page) {
  const early = page.locator('.toast, .notice').filter({ has: message(page) });
  if (await early.count()) await early.getByRole('button', { name: 'Dismiss message' }).click();
  await expect(message(page)).toHaveCount(0);
  await page.evaluate(() => localStorage.removeItem('owo-pace-told'));
}

/** As if no alarm had been told yet. */
async function tellAgain(page: Page) {
  await page.evaluate(() => localStorage.removeItem('owo-pace-told'));
  await page.reload();
}

test('as long as all is well, it is one line that opens and closes by hand', async ({ page, world }) => {
  limits(world, { claude: [CALM], codex: [OTHER] });
  await desks(page, world);
  await expect(line(page)).toContainText('Claude Code');
  await expect(line(page)).toContainText('5 hours: 64% left');
  await expect(line(page)).toContainText(new RegExp(`about \\d\\d% used at reset ${AT}`));
  await expect(line(page)).toContainText('5 hours: 76% left');
  await expect(line(page).locator(tag)).toHaveText(['Enough', 'Enough']);
  expect(await colourOf(line(page).locator(tag).first())).toBe('green');
  await expect(account(page, 'Codex')).toBeHidden();
  // Late in the evening it also names the day. With wide letters that takes a second line.
  expect((await line(page).boundingBox())!.height).toBeLessThan(90);

  // The keyboard stays where it was used.
  await line(page).focus();
  await page.keyboard.press('Enter');
  await expect(account(page, 'Codex')).toContainText('That is enough.');
  await expect(line(page)).toBeHidden();
  const close = paces(page).getByRole('button', { name: 'Collapse all quota charts' });
  await expect(close).toHaveCount(2);
  await expect(close.first()).toBeFocused();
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
  await expect(claude.locator('.pace__hero strong')).toHaveText('33% left');
  await expect(claude).toContainText('67% used');
  await expect(claude.locator('figcaption')).toHaveText('Total used');
  await expect(loud(page)).toHaveCount(0);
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
  await expect(claude.locator('.pace__hero strong')).toHaveText('34% left');
  await expect(claude.locator('.pace__hero')).toContainText('66% used');
  await expect(claude.locator('.desk-remaining')).toHaveText(/^(5|6)\d:\d\d until empty$/);
  await expect(claude).toContainText(new RegExp(`gone ${AT}, \\d\\d min before the reset`));
  await expect(claude).toContainText(/about \d\d% less/);
  await expect(claude.locator('[data-of=without]')).toBeVisible();
  // It counts, and only there.
  const before = await claude.locator('.desk-remaining').innerText();
  await expect(claude.locator('.desk-remaining')).not.toHaveText(before);
  for (const plan of await call(page, 'GET', '/plans?refresh=false')) expect(mistakes('Plan', plan)).toEqual([]);

  await expect(loud(page)).toHaveCount(1);
  await forgetEarly(page);
  await readAgain(page);
  await page.waitForTimeout(2_000);
  // The row says it already, so there is no message as well.
  await expect(message(page)).toHaveCount(0);
  await claude.getByRole('button', { name: 'Got it' }).click();
  await expect(loud(page)).toHaveCount(0);
  await expect(claude.getByRole('button', { name: 'See who uses most' })).toBeFocused();
  await page.reload();
  await openView(page, 'Board');
  await expect(claude).toContainText('Runs out early');
  await expect(loud(page)).toHaveCount(0);

  // It gets worse, so it is heard again.
  say(91, ALARM.left);
  await call(page, 'GET', '/plans?refresh=true');
  await page.reload();
  await openView(page, 'Board');
  await expect(claude).toContainText('Stop what can wait now');
  await expect(loud(page)).toHaveCount(1);
  await claude.getByRole('button', { name: 'See who uses most' }).click();
  await expect(page.getByRole('dialog').getByRole('tab', { name: 'Usage' })).toHaveAttribute('aria-selected', 'true');
});

test('a row that was closed opens again when it cannot wait, and no message says the same', async ({ page, world }) => {
  const say = teller(world);
  limits(world, { claude: [{ ...ALARM, read: ALARM.read.slice(0, -1) }] });
  say(66, ALARM.left);
  await desks(page, world);
  await expect(loud(page)).toHaveCount(1);
  await forgetEarly(page);
  await paces(page).getByRole('button', { name: 'Collapse all quota charts' }).click();
  await expect(line(page)).toContainText('Runs out early');
  // The same once more is no news, nor does a message say what the closed row had said.
  await readAgain(page);
  await page.waitForTimeout(2_000);
  await expect(message(page)).toHaveCount(0);
  await expect(line(page)).toBeVisible();

  say(91, ALARM.left);
  await readAgain(page);
  await expect(account(page, 'Claude Code')).toContainText('Stop what can wait now');
  await expect(loud(page)).toHaveCount(1);
  await page.waitForTimeout(2_000);
  await expect(message(page)).toHaveCount(0);
  // Nor does the other one, that only little is left.
  await expect(page.getByText(/only \d+% left/)).toHaveCount(0);
});

test('an alarm takes the card back from the limit that was picked', async ({ page, world }) => {
  const say = teller(world);
  limits(world, { claude: [{ ...CALM, read: CALM.read.slice(0, -1) }, { ...WEEKLY, read: WEEKLY.read.slice(0, -1) }] });
  say(36, CALM.left, 44);
  await desks(page, world);
  await line(page).click();
  const claude = account(page, 'Claude Code');
  const [five, week] = ['5 hours', 'Week'].map((name) => claude.getByRole('button', { name, exact: true }));
  await week!.click();
  await expect(claude.locator('.pace__hero strong')).toHaveText('56% left');

  say(90, CALM.left, 44);
  await readAgain(page);
  await expect(five!).toHaveAttribute('aria-pressed', 'true');
  await expect(claude).toContainText('Runs out early');
  await expect(loud(page)).toHaveCount(1);
  // Whoever goes back to the week now knows about it.
  await week!.click();
  await expect(claude.locator('.pace__hero strong')).toHaveText('56% left');
  await page.waitForTimeout(2_000);
  await expect(week!).toHaveAttribute('aria-pressed', 'true');
});

test('a message comes when something covers the row', async ({ page, world }) => {
  const say = teller(world);
  limits(world, { claude: [{ ...ALARM, read: ALARM.read.slice(0, -1) }] });
  say(66, ALARM.left);
  await desks(page, world);
  // Here we want the forecast warning itself. A reserve would take its place.
  await call(page, 'PUT', '/plans/claude', { keep_session: 0 });
  const button = account(page, 'Claude Code').getByRole('button', { name: 'See who uses most' });
  await expect(button).toBeVisible();
  await forgetEarly(page);
  await readAgain(page);
  await page.waitForTimeout(2_000);
  // Nothing was said so far: the row is in sight.
  await expect(message(page)).toHaveCount(0);
  await button.click();
  await expect(page.getByRole('dialog')).toBeVisible();
  say(91, ALARM.left);
  await readAgain(page);
  await expect(message(page).first()).toBeVisible();
});

test('a row that closes by itself leaves the keyboard in its place', async ({ page, world }) => {
  const say = teller(world);
  limits(world, { claude: [{ ...ALARM, read: ALARM.read.slice(0, -1) }] });
  say(66, ALARM.left);
  await desks(page, world);
  const button = account(page, 'Claude Code').getByRole('button', { name: 'See who uses most' });
  await button.focus();
  await expect(button).toBeFocused();
  // The provider gives it back before its time.
  say(4, ALARM.left);
  await readAgain(page);
  await expect(line(page)).toContainText('Not clear yet');
  await expect(line(page)).toBeFocused();
});

test('a time that has passed is not announced any more', async ({ page, world }) => {
  limits(world, { claude: [OVER] });
  await desks(page, world);
  const claude = account(page, 'Claude Code');
  await expect(claude).toContainText('Probably used up by now.');
  await expect(claude).toContainText(new RegExp(`The reset is ${AT}`));
  await expect(claude.locator('.pace__hero strong')).toHaveText('7% left');
  await expect(claude).not.toContainText(/gone/);
});

test('says which account cannot be read, beside the one that can', async ({ page, world, ui }) => {
  const silent = join(world.folder, 'codex-is-silent');
  writeFileSync(silent, '#!/bin/sh\nexit 1\n', { mode: 0o755 });
  world.env.OWO_GIT_AGENT_CODEX = silent;
  limits(world, { claude: [CALM] });
  await desks(page, world);
  await readAgain(page);
  await expect(paces(page)).toContainText('The limits of Codex could not be read');
  await expect(line(page)).toContainText('5 hours: 64% left');
  await expect(paces(page).getByRole('button', { name: 'Try again' })).toBeVisible();
  for (const width of widths([1360, 320])) {
    await page.setViewportSize({ width, height: 860 });
    await check(page, `paces-missing-${ui}-${width}`);
  }
});

test('elsewhere, a message says it once', async ({ page, world }) => {
  limits(world, { claude: [ALARM] });
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  // It can have been told before the page was opened with the project.
  await tellAgain(page);
  const whole = page.getByText(new RegExp(`^Claude Code · 5 hours is gone ${AT}, \\d\\d min before the reset$`));
  await expect(whole).toBeVisible();
  await page.reload();
  await openView(page, 'History');
  await expect(page.getByText('feat: start').first()).toBeVisible();
  await page.waitForTimeout(2_000);
  await expect(message(page)).toHaveCount(0);
});

test('whoever does not want to be warned only sees it', async ({ page, world }) => {
  limits(world, { claude: [ALARM] });
  await desks(page, world);
  await call(page, 'PUT', '/plans/claude', { watched: false, threshold: null });
  await tellAgain(page);
  await openView(page, 'Board');
  await expect(line(page)).toContainText('Runs out early');
  await expect(line(page)).toContainText(new RegExp(`gone ${TIME}`));
  await expect(loud(page)).toHaveCount(0);
  await expect(message(page)).toHaveCount(0);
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

test('used up without a reset says that nobody knows it', async ({ page, world }) => {
  limits(world, { claude: [{ ...EMPTY, left: null }] });
  await desks(page, world);
  const claude = account(page, 'Claude Code');
  await expect(claude).toContainText('Used up. It is not known when it is back.');
  await expect(claude.locator('.pace__hero strong')).toHaveText('0% left');
  await expect(claude.locator('.pace__hero')).toContainText('100% used');
});

test('the most urgent limit comes first, and the others are one click away', async ({ page, world }) => {
  limits(world, { claude: [CALM, { ...WEEKLY, read: WEEKLY.read.map(([ago, used]) => [ago, Math.round(used * 1.7)]) }] });
  await desks(page, world);
  const claude = account(page, 'Claude Code');
  await expect(claude).toContainText('Runs out early');
  await expect(claude.locator('.desk-remaining')).toContainText(/^2\d hr/);
  await claude.getByRole('button', { name: '5 hours', exact: true }).click();
  await expect(claude).toContainText('That is enough.');
  await expect(claude.locator('.pace__hero strong')).toHaveText('64% left');
});

test('nothing is asked until the user wants it', async ({ page, world }) => {
  const say = teller(world);
  say(20, 200);
  await desks(page, world);
  await expect(paces(page)).toContainText('were not read yet');
  await paces(page).getByRole('button', { name: 'Read now' }).click();
  await expect(line(page)).toContainText('5 hours: 80% left');
  await expect(line(page)).toContainText('Not clear yet');
});

test('without motion it says the same, and nothing beats', async ({ page, world }) => {
  limits(world, { claude: [PRESSING], codex: [OTHER] });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await desks(page, world);
  const claude = account(page, 'Claude Code');
  await expect(claude).toContainText('Runs out early');
  await expect(claude.locator('.desk-remaining')).toContainText(/^\d+:\d\d/);
  expect(await claude.evaluate((element) => element.getAnimations({ subtree: true }).filter((one) => one.playState === 'running').length)).toBe(0);
});

test('narrow desks start on one line even when tight and either arrow restores it', async ({ page, world, ui }) => {
  limits(world, { claude: [TIGHT], codex: [OTHER] });
  await desks(page, world);
  await page.setViewportSize({ width: 860, height: 720 });
  await settled(page);
  await expect(line(page)).toBeVisible();
  await expect(line(page)).toContainText('33% left');
  await expect(line(page)).toContainText('76% left');
  const top = await line(page).locator('.pace-brief').evaluateAll((items) => items.map((item) => item.getBoundingClientRect().top));
  expect(top).toHaveLength(2);
  expect(top[0]).toBe(top[1]);
  await check(page, `paces-folded-${ui}-860`);
  for (const index of [0, 1]) {
    await line(page).click();
    await expect(account(page, 'Claude Code').getByRole('img')).toBeVisible();
    await expect(account(page, 'Codex').getByRole('img')).toBeVisible();
    await paces(page).getByRole('button', { name: 'Collapse all quota charts' }).nth(index).click();
    await expect(line(page)).toBeFocused();
  }
  await page.setViewportSize({ width: 1360, height: 860 });
  await expect(account(page, 'Claude Code')).toBeVisible();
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
      if (name === 'open' || name === 'unclear' || (width <= 900 && name !== 'calm')) await line(page).click();
      await expect(name === 'calm' ? line(page) : account(page, 'Codex')).toBeVisible();
      await check(page, `paces-${name}-${ui}-${language}-${scheme}-${width}`);
    }
  });
}
