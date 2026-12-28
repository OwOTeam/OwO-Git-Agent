import type { Locator, Page } from '@playwright/test';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { check, colourOf, settled } from './checks';
import { hosted, signedIn } from './hub';
import { test } from './outside';
import { onPhone } from './phones';
import { call, expect, open, openView, sync, type Repo, type World } from './world';

/** A project that is on GitHub, with a branch of its own. */
async function shop(page: Page, world: World): Promise<{ repo: Repo; bare: Repo }> {
  signedIn(world);
  const bare = hosted(world, 'shop');
  const repo = world.repo('shop');
  repo.write('menu.txt', 'one\n');
  repo.write('.github/workflows/ci.yml', 'on: push\n');
  repo.write('.github/workflows/nightly.yml', 'on:\n  workflow_dispatch:\n');
  repo.commit('feat: a menu');
  repo.git('remote', 'add', 'origin', 'git@github.com:ann/shop.git');
  repo.git('push', '-q', bare.path, 'main');
  repo.git('fetch', '-q', bare.path, 'main:refs/remotes/origin/main');
  repo.git('switch', '-q', '-c', 'topic');
  repo.write('menu.txt', 'two\n');
  repo.commit('feat: another menu');
  repo.git('tag', 'v1.0.0');
  await open(page, world, [repo]);
  await openView(page, 'GitHub');
  return { repo, bare };
}

const section = (page: Page, name: string) => page.getByRole('group', { name: 'Parts of GitHub' }).getByRole('button', { name }).click();
const dialog = (page: Page, name: string) => page.getByRole('dialog').getByRole('button', { name, exact: true }).click();

test('creates a repository without pushing', async ({ page, world, outside, ui }) => {
  expect(outside.hub.created).toBeNull();
  const bare = hosted(world, 'my-shop');
  const repo = world.repo('my shop');
  repo.write('a.txt', 'a\n');
  repo.commit('first');
  signedIn(world);
  await open(page, world, [repo]);
  const settings = await call(page, 'GET', '/settings');
  for (const { language, width } of [{ language: 'zh-CN', width: 1024 }, { language: 'en', width: 1360 }, { language: 'de', width: 320 }]) {
    await call(page, 'PUT', '/settings', { ...settings, language });
    await page.setViewportSize({ width, height: 860 });
    await page.reload();
    await openView(page, 'GitHub');
    await expect(page.locator('form select')).toHaveValue('ann');
    await check(page, `${ui}-hub-create-${language}-${width}`);
  }
  await page.getByRole('button', { name: 'SSH', exact: true }).click();
  await page.getByRole('button', { name: 'Create only' }).click();
  await expect(page.getByRole('dialog')).toContainText('Nothing is pushed for now.');
  await dialog(page, 'Create only');
  await expect(page.getByText('Nothing was pushed yet.')).toBeVisible();
  // The project is connected, so the page of GitHub is there and pushing works.
  await expect(page.getByRole('link', { name: 'Open ann/my-shop on GitHub' })).toBeVisible();
  expect(bare.git('branch', '--list')).toBe('');
  await sync(page, ui, 'Push');
  await expect(page.getByRole('dialog')).toContainText('Private repository');
  await dialog(page, 'Push');
  await expect.poll(() => bare.git('branch', '--list')).toContain('main');
  expect(bare.git('rev-parse', 'main')).toBe(repo.git('rev-parse', 'HEAD'));
});

test('signs in, creates a repository and pushes', async ({ page, world, outside }) => {
  const bare = hosted(world, 'my-shop');
  const repo = world.repo('my shop');
  repo.write('a.txt', 'a\n');
  repo.commit('first');
  await open(page, world, [repo]);
  await openView(page, 'GitHub');
  await page.getByRole('button', { name: 'Sign in to GitHub' }).click();
  await expect(page.getByText('AB12-CD34')).toBeVisible();
  signedIn(world);
  const name = page.getByRole('textbox', { name: 'Name' });
  await expect(name).toHaveValue('my-shop', { timeout: 15_000 });
  await name.fill('our shop!');
  await expect(page.getByText('It will be called ann/our-shop.')).toBeVisible();
  await name.fill('my-shop');
  await page.getByRole('button', { name: 'SSH', exact: true }).click();
  await page.getByRole('button', { name: 'Public', exact: true }).click();
  await page.getByRole('button', { name: 'Create and push' }).click();
  // Opening the code to everybody needs a second look.
  await dialog(page, 'Cancel');
  expect(outside.hub.created).toBeNull();
  await page.getByRole('button', { name: 'Private', exact: true }).click();
  await page.getByRole('button', { name: 'Create and push' }).click();
  await dialog(page, 'Create and push');
  await expect(page.getByRole('link', { name: 'ann/my-shop' })).toBeVisible();
  expect(bare.git('rev-parse', 'main')).toBe(repo.git('rev-parse', 'HEAD'));
  expect(outside.hub.calls.find((line) => line.startsWith('POST /user/repos'))).toContain('"private":true');
});

test('begins with the README, if there is one', async ({ page, world, outside, ui }) => {
  outside.hub.readme =
    '# Shop\n\nRead [the plan](docs/plan.md), [the end](#the-end) or [the web](https://example.com).\n\n' +
    '![Plan](docs/plan.svg) ![Badge](https://img.example.com/b.svg)\n\n```sh\nnpm test\n```\n\n' +
    `${'A paragraph that needs some room.\n\n'.repeat(30)}## The end\n\nThanks.\n<script>document.title='x'</script>\n`;
  await shop(page, world);
  const home = page.getByRole('region', { name: 'README.md' });
  await expect(home.getByRole('heading', { name: 'Shop', exact: true })).toBeVisible();
  // Pictures come from the repository, never from elsewhere.
  const picture = home.getByAltText('Plan');
  await expect(picture).toHaveJSProperty('naturalWidth', 120);
  await expect(picture).toHaveRole('button');
  await expect(home.locator('[data-external]')).toHaveCount(1);
  await expect(home.getByRole('link', { name: 'the plan' })).toHaveAttribute('href', 'https://github.com/ann/shop/blob/main/docs/plan.md');
  await check(page, `${ui}-hub-home`);
  await home.getByRole('link', { name: 'the end' }).click();
  await expect(home.getByRole('heading', { name: 'The end' })).toBeInViewport();
  await expect(page).toHaveTitle(/^shop/);

  await section(page, 'CI');
  await expect(page.getByText('Fix the menu').or(page.locator('.hub-rows, .hub .rows')).first()).toBeVisible();
  await onPhone(page, { width: 390, height: 860 }, async () => {
    await section(page, 'Home');
    await check(page, `${ui}-hub-home-phone`);
  });

  // Without a README, there is no such choice.
  outside.hub.readme = null;
  await page.reload();
  await openView(page, 'GitHub');
  await expect(page.getByRole('group', { name: 'Parts of GitHub' }).getByRole('button', { name: 'CI' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Home', exact: true })).toHaveCount(0);
});

test('the repository and its README stand in two parts, with stars and forks at the name', async ({ page, world, outside, ui }) => {
  const home = page.locator('.hub-home');
  const [about, readme] = [home.locator('.hub-part').first(), home.locator('.hub-part').last()];
  const stars = about.getByRole('link', { name: '12345 stars' });
  const forks = about.getByRole('link', { name: '1 fork', exact: true });
  outside.hub.readme = '# <img src="docs/plan.svg" alt="" width="40"> Our Shop\n\nWords.\n';
  await shop(page, world);
  await expect(about.getByRole('heading')).toHaveText('ann / shop');
  await expect(about).toContainText('A shop');
  await expect(stars).toHaveText('12.3K');
  await expect(forks).toHaveText('1');
  // The lists behind the numbers are a 404 for whoever is not signed in.
  for (const count of [stars, forks]) await expect(count).toHaveAttribute('href', 'https://github.com/ann/shop');
  // Right of the name, and in its line
  const [name, count] = await Promise.all([about.getByRole('heading').boundingBox(), stars.boundingBox()]);
  expect(count!.x).toBeGreaterThan(name!.x + name!.width);
  expect(Math.abs(count!.y + count!.height / 2 - name!.y - name!.height / 2)).toBeLessThan(4);
  // The README has a title of its own, and nothing of the program in it.
  await expect(readme).toContainText('README.md');
  await expect(readme.getByRole('heading', { name: 'Our Shop' })).toBeVisible();
  await expect(readme.locator('.hub-counts')).toHaveCount(0);
  const [upper, lower] = await Promise.all([about.boundingBox(), readme.boundingBox()]);
  expect(lower!.y - upper!.y - upper!.height).toBeGreaterThanOrEqual(8);
  expect([lower!.x, lower!.width]).toEqual([upper!.x, upper!.width]);
  await check(page, `${ui}-hub-counts-title`);

  // Nobody can star what nobody sees.
  outside.hub.details = { private: true };
  await page.reload();
  await openView(page, 'GitHub');
  await expect(readme).toContainText('Words.');
  await expect(about.getByRole('heading')).toHaveText('ann / shop');
  await expect(stars).toHaveCount(0);
});

test('leads to the repository and says more about it on request', async ({ page, world, outside, ui }) => {
  const name = 'a-shop-with-a-name-that-does-not-fit-into-a-narrow-column';
  const description = 'Everything about the shop: the menu, the prices, the opening hours and the people who work there.';
  outside.hub.details = { name, description, private: true };
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
  await shop(page, world);
  const sign = page.getByRole('link', { name: `Open ann/${name} on GitHub` });
  const card = page.getByRole('group', { name: `ann/${name}` });
  await expect(sign).toHaveAttribute('href', 'https://github.com/ann/shop');
  await expect(card).toHaveCount(0);

  // The mouse opens it, can go into it, and closes it by leaving.
  await sign.hover();
  await expect(card.getByText(description)).toBeVisible();
  await expect(card).toContainText('Private');
  // Nobody can star what nobody sees.
  await expect(card.getByRole('link', { name: /star/ })).toHaveCount(0);
  await check(page, `${ui}-hub-card`);
  const copy = card.getByRole('button', { name: 'Copy the address' });
  await copy.click();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('https://github.com/ann/shop');
  await expect(card).toBeVisible();
  await page.mouse.move(700, 700);
  await expect(card).toHaveCount(0);

  // The keyboard reaches everything in it. Escape closes only the card.
  await page.getByRole('group', { name: 'Parts of GitHub' }).getByRole('button').first().focus();
  await page.keyboard.press('Shift+Tab');
  await expect(sign).toBeFocused();
  await expect(card).toBeVisible();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Tab');
  await expect(copy).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(card).toHaveCount(0);
  await expect(sign).toBeFocused();

  // Without a mouse, a click leads to GitHub at once, and a tap opens the card first.
  const opened: string[] = [];
  await page.context().route('https://github.com/**', (route) => {
    opened.push(route.request().url());
    return route.fulfill({ body: 'GitHub' });
  });
  const tap = () => sign.evaluate((link) => link.dispatchEvent(new PointerEvent('click', { pointerType: 'touch', bubbles: true, cancelable: true })));
  expect(await tap()).toBe(false);
  await expect(card).toBeVisible();
  expect(opened).toEqual([]);
  const [other] = await Promise.all([page.waitForEvent('popup'), card.getByRole('link', { name }).click()]);
  await other.waitForLoadState();
  expect(opened).toEqual(['https://github.com/ann/shop']);
  await other.close();
  await onPhone(page, { width: 320, height: 860 }, async () => {
    // A new size closes the card, and the page hears of it a moment later.
    await settled(page);
    await sign.focus();
    await page.keyboard.press('Shift+Tab');
    await page.keyboard.press('Tab');
    await expect(card).toBeVisible();
    await check(page, `${ui}-hub-card-phone`);
  });
});

test('shows why CI failed and runs it again', async ({ page, world, outside }) => {
  await shop(page, world);
  await expect(page.getByRole('list', { name: 'CI' }).getByRole('button')).toHaveCount(2);
  const log = page.getByRole('region', { name: 'Log' });
  // The log shows the error, not its beginning. How much of the log fits into the window depends on the font.
  const inSight = () =>
    log.getByText('Process completed with exit code 1.').evaluate((line) => {
      const [row, frame] = [line, line.closest('[aria-label="Log"]')!].map((element) => element.getBoundingClientRect());
      return row!.top >= frame!.top && row!.bottom <= frame!.bottom + 1;
    });
  await expect.poll(inSight).toBe(true);
  await expect(page.locator('.run-links a')).toBeVisible();
  await expect(log).toContainText('expected 1, received 2');
  await expect(log).not.toContainText('[31m');
  // Both cost time again, so they are orange.
  for (const name of ['Run failed jobs again', 'Run all again']) {
    expect(await colourOf(page.getByRole('button', { name })), name).toBe('orange');
  }
  await page.getByRole('button', { name: 'Run failed jobs again' }).click();
  await expect(page.getByRole('button', { name: 'Run failed jobs again' })).toHaveCount(0);
  expect(outside.hub.rerun).toBe(true);
  // Only the workflow that allows it is offered.
  await page.getByText('Start a workflow').click();
  await expect(page.getByRole('combobox').first().getByRole('option')).toHaveText(['Nightly']);
  await page.getByRole('button', { name: 'Start', exact: true }).click();
  await expect(page.getByText('“Nightly” was started')).toBeVisible();
});

test('the colour of a run says how it ended', async ({ page, world, outside, ui }) => {
  outside.hub.ended = ['cancelled', 'skipped', 'stale', 'timed_out', null, 'waiting', 'action_required'];
  await shop(page, world);
  const list = page.getByRole('list', { name: 'CI' });
  await expect(list.getByRole('button')).toHaveCount(9);
  const label = (row: Locator, words: string) => row.getByText(words, { exact: true });
  const row = (title: string) => list.getByRole('button').filter({ hasText: title });
  // The chosen row has another ground. That must not take the colour away.
  await expect(list.locator('[aria-current]')).toContainText('failed');
  // All of them end at the same line, however long the title is.
  const ends = await list.locator('.tag, .badge').evaluateAll((labels) => labels.map((label) => Math.round(label.getBoundingClientRect().right)));
  expect(ends).toHaveLength(9);
  expect(Math.max(...ends) - Math.min(...ends)).toBeLessThanOrEqual(1);
  const heights = await list.locator('.tag, .badge').evaluateAll((labels) => labels.map((label) => Math.round(label.getBoundingClientRect().height)));
  expect(Math.max(...heights) - Math.min(...heights)).toBeLessThanOrEqual(1);
  for (const scheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme: scheme });
    await settled(page);
    expect(await colourOf(label(list.locator('[aria-current]'), 'failed'))).toBe('red');
    expect(await colourOf(label(row('ended: timed_out'), 'failed'))).toBe('red');
    expect(await colourOf(label(row('docs: explain the menu'), 'passed'))).toBe('green');
    expect(await colourOf(label(row('ended: cancelled'), 'cancelled'))).toBe('grey');
    expect(await colourOf(label(row('ended: skipped'), 'skipped'))).toBe('grey');
    expect(await colourOf(label(row('ended: stale'), 'skipped'))).toBe('grey');
    expect(await colourOf(label(row('ended: null'), 'running'))).toBe('blue');
    // Somebody has to act, which is not the same as standing in line.
    for (const end of ['waiting', 'action_required']) expect(await colourOf(label(row(`ended: ${end}`), 'needs approval'))).toBe('orange');
    const jobs = page.getByRole('list', { name: 'Jobs' });
    expect(await colourOf(jobs.getByText('failed', { exact: true }).first())).toBe('red');
    expect(await colourOf(jobs.getByText('passed', { exact: true }).first())).toBe('green');
    await check(page, `${ui}-hub-ended-${scheme}`);
  }
  await row('ended: null').click();
  expect(await colourOf(page.getByRole('button', { name: 'Stop the run' }))).toBe('orange');
  await check(page, `${ui}-hub-running`);
  await page.getByRole('button', { name: 'Stop the run' }).click();
  expect(await colourOf(page.getByRole('dialog').getByRole('button', { name: 'Stop the run' }))).toBe('orange');
});

test('publishes a release for a tag that is pushed first', async ({ page, world, outside }) => {
  const { bare } = await shop(page, world);
  await section(page, 'Releases');
  await page.getByRole('button', { name: 'New release' }).click();
  await page.getByRole('button', { name: 'Let GitHub list the changes' }).click();
  await dialog(page, 'Push the tag');
  // The tag carries no signature, which has to be confirmed as anywhere else.
  outside.hub.tags.add('v1.0.0');
  await dialog(page, 'Push unsigned');
  await expect(page.getByLabel('What is new')).toHaveValue(/A new menu/);
  expect(bare.git('tag')).toBe('v1.0.0');
  await page.getByRole('button', { name: 'Save as draft' }).click();
  await expect(page.getByRole('heading', { name: 'What changed' })).toBeVisible();
  const file = join(world.folder, 'shop.zip');
  writeFileSync(file, 'content of the file');
  await page.getByLabel('Attach files').setInputFiles(file);
  await expect(page.getByRole('link', { name: 'shop.zip' })).toBeVisible();
  expect(outside.hub.uploaded).toBe('content of the file');
  await page.getByRole('button', { name: 'Publish' }).click();
  await dialog(page, 'Publish');
  await expect(page.getByText('v1.0.0 is published')).toBeVisible();
  expect(outside.hub.releases[0]!.draft).toBe(false);
});

test('writes an issue, answers and closes it', async ({ page, world, outside }) => {
  await shop(page, world);
  await section(page, 'Issues');
  // Text from strangers is shown, but nothing in it runs.
  await expect(page.locator('strong').getByText('Bold')).toBeVisible();
  await expect(page).toHaveTitle(/^shop - OwO!/);
  await page.getByRole('button', { name: 'New issue' }).click();
  await page.getByLabel('Title').fill('Prices are missing');
  await page.getByLabel('Description').fill('They used to be **there**.');
  // Looking something up elsewhere does not cost what was typed.
  await openView(page, 'Changes');
  await openView(page, 'GitHub');
  await section(page, 'Issues');
  await page.getByRole('button', { name: 'New issue' }).click();
  await expect(page.getByLabel('Title')).toHaveValue('Prices are missing');
  await expect(page.getByLabel('Description')).toHaveValue('They used to be **there**.');
  await page.getByRole('button', { name: 'Create issue' }).click();
  await expect(page.getByRole('heading', { name: 'Prices are missing' })).toBeVisible();
  await page.getByLabel('Your comment').fill('Found it.');
  await page.getByRole('button', { name: 'Comment', exact: true }).click();
  await expect(page.getByText('Found it.')).toBeVisible();
  await expect(page.getByLabel('Your comment')).toHaveValue('');
  await page.getByRole('button', { name: 'Close as done' }).click();
  await expect(page.getByRole('button', { name: 'Reopen' })).toBeVisible();
  expect(outside.hub.issues[0]).toMatchObject({ state: 'CLOSED', reason: 'COMPLETED' });
});

test('pushes the branch for a pull request and merges what was seen', async ({ page, world, outside }) => {
  const { repo, bare } = await shop(page, world);
  await section(page, 'Pull requests');
  await expect(page.getByText('Looks good.')).toBeVisible();
  await page.getByRole('button', { name: 'New pull request' }).click();
  await page.getByLabel('Title').fill('Another menu');
  await page.getByRole('button', { name: 'Create pull request' }).click();
  await dialog(page, 'Push and create');
  await expect(page.getByRole('heading', { name: 'Another menu' })).toBeVisible();
  expect(bare.git('rev-parse', 'topic')).toBe(repo.git('rev-parse', 'HEAD'));
  await page.getByRole('button', { name: 'Squash', exact: true }).click();
  await page.getByRole('checkbox', { name: /Delete the branch topic/ }).check();
  await page.getByRole('button', { name: 'Merge', exact: true }).click();
  await expect(page.getByRole('dialog')).toContainText('Delete the branch topic');
  await dialog(page, 'Merge');
  await expect(page.getByText('#13 is merged into main')).toBeVisible();
  const merge = outside.hub.calls.find((line) => line.startsWith('PUT /repos/ann/shop/pulls/13/merge'));
  expect(merge).toContain('"merge_method":"squash"');
  expect(merge).toContain('"sha":"c0ffee"');
  expect(outside.hub.calls.some((line) => line.startsWith('DELETE /repos/ann/shop/git/refs/heads/topic'))).toBe(true);
  // The token is never written down.
  const logs = join(world.folder, 'home/logs');
  const written = readdirSync(logs).map((file) => readFileSync(join(logs, file), 'utf8')).join('');
  expect(written).not.toMatch(/Bearer|Another menu/);
});

const LOOKS = [
  { language: 'en', scheme: 'light', width: 1360 },
  { language: 'de', scheme: 'dark', width: 1024 },
  { language: 'zh-CN', scheme: 'dark', width: 1360 },
  { language: 'de', scheme: 'light', width: 390 },
  { language: 'zh-CN', scheme: 'light', width: 320 },
] as const;

for (const { language, scheme, width } of LOOKS) {
  test(`GitHub looks right: ${language}, ${scheme}, ${width}px`, async ({ page, world, ui, outside }) => {
    expect(outside.hub.created).toBeNull();
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width, height: 860 });
    await shop(page, world);
    const settings = await call(page, 'GET', '/settings');
    await call(page, 'PUT', '/settings', { ...settings, language });
    await page.reload();
    await openView(page, 'GitHub');
    const sections = page.locator('.hub-head > :last-child').getByRole('button');
    for (const [at, name] of ['runs', 'pulls', 'issues', 'releases'].entries()) {
      await sections.nth(at).click();
      await page.waitForLoadState('networkidle');
      await check(page, `${ui}-hub-${language}-${scheme}-${width}-${name}`);
      if (ui === 'glass' && width < 1024) {
        await page.locator('.left .rows button').first().click();
        await check(page, `${ui}-hub-${language}-${scheme}-${width}-${name}-right`);
        await page.locator('.top .icon-btn.narrow').click();
      }
    }
  });
}
