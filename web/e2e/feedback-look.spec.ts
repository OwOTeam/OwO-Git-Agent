import type { Page } from '@playwright/test';
import { check } from './checks';
import { throughFilm } from './guide';
import { talk } from './talks';
import { call, expect, open, test, type World } from './world';

interface Look {
  language: 'en' | 'zh-CN' | 'de';
  scheme: 'light' | 'dark';
  width: number;
}

const LOOKS: Look[] = [
  { language: 'zh-CN', scheme: 'light', width: 1360 },
  { language: 'en', scheme: 'dark', width: 1360 },
  { language: 'de', scheme: 'dark', width: 1024 },
  { language: 'de', scheme: 'light', width: 390 },
  { language: 'zh-CN', scheme: 'dark', width: 320 },
];

/** A project that shows everything: long names, tags, work to push, conversations. */
async function start(page: Page, world: World, look: Look, setting: object = {}) {
  await page.emulateMedia({ colorScheme: look.scheme });
  await page.setViewportSize({ width: look.width, height: 860 });
  world.env.SHELL = '/bin/sh';
  const repo = world.repo('online-shop');
  repo.write('src/a.rs', 'fn main() {\n    println!("one");\n}\n');
  repo.commit('feat: one');
  repo.git('tag', 'v1.0.0');
  const remote = `${world.folder}/online-shop.git`;
  repo.git('clone', '-q', '--bare', '.', remote);
  repo.git('remote', 'add', 'origin', remote);
  repo.git('push', '-q', '-u', 'origin', 'main');
  repo.git('branch', 'feature/a-long-name-for-a-branch-that-has-to-wrap-on-every-phone');
  for (const name of ['fix/one', 'fix/two', 'fix/three']) repo.git('branch', name);
  for (const part of ['two', 'three']) {
    repo.write(`${part}.txt`, `${part}\n`);
    repo.commit(`feat: a longer subject about part ${part} of the shop, which will not fit into one line`);
  }
  repo.write('src/a.rs', 'fn main() {\n    println!("two");\n}\n');
  repo.write('new.txt', '1\n');
  const reply = 'Done.\n\n## Not done yet\n- Export the list as a spreadsheet\n- Remember the order\n';
  talk(world, repo, 'a', { title: '[done] User list', request: 'Sort the user list', reply });
  talk(world, repo, 'b', {
    title: '[WIP] Single sign-on',
    request: 'Let customers sign in with their own accounts',
    steps: { 'Write the endpoint': true, 'Build the form': false },
  });
  await open(page, world, [repo]);
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, language: look.language, ...setting });
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('lang', look.language);
}

/** How much room the text has in a row. */
const wide = (page: Page, words: string) => page.locator(words).first().evaluate((element) => element.getBoundingClientRect().width);
const window = (page: Page) => page.locator('dialog[open]').last();
async function view(page: Page, name: 'history' | 'branches' | 'board') {
  const place = page.locator(`[data-tour~="view-${name}"]:visible`).first();
  await place.click();
  // On phones the board is behind "More", after the tasks.
  if ((await place.getAttribute('aria-haspopup')) === 'menu') await page.getByRole('menuitemradio').nth(1).click();
}

for (const look of LOOKS) {
  const title = `${look.language}, ${look.scheme}, ${look.width}px`;
  const prefix = `${look.language}-${look.scheme}-${look.width}`;

  test(`history, tools and terminal look right: ${title}`, async ({ page, world, ui }) => {
    await start(page, world, look, { confirm_changes: true });
    const narrow = ui === 'glass' && look.width < 1024;
    // The question before staging.
    await page.getByRole('button', { name: /^(Stage all|全部暂存|Alle vormerken)$/ }).click();
    await check(page, `${ui}-${prefix}-a-question`);
    await page.keyboard.press('Escape');

    await view(page, 'history');
    const rows = page.locator(ui === 'glass' ? '.commit-row > li' : '.commits > li');
    await expect(rows).toHaveCount(3);
    await check(page, `${ui}-${prefix}-b-history`);
    await rows.first().click({ button: 'right' });
    await check(page, `${ui}-${prefix}-c-menu`);
    await page.keyboard.press('Escape');
    if (narrow) {
      await rows.last().getByRole('button').click();
      await check(page, `${ui}-${prefix}-d-commit`);
      await page.locator('.top .icon-btn:visible').first().click();
      if (look.width >= 650) await page.locator('.top .narrow:visible').click();
      await view(page, 'history');
    }
    await page
      .locator('.icon-btn, .button--icon')
      .and(page.getByRole('button', { name: /pushed|推送|gepusht/ }))
      .click();
    await expect(page.locator('.tidy__row')).toHaveCount(2);
    // A message is read in lines and not word by word.
    expect(await wide(page, '.tidy__text')).toBeGreaterThan(200);
    await check(page, `${ui}-${prefix}-e-tidy`);
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: /^(Contributors|贡献者|Mitwirkende)/ }).click();
    await expect(page.locator('.person')).toHaveCount(1);
    await check(page, `${ui}-${prefix}-f-people`);

    await view(page, 'branches');
    await page.getByRole('button', { name: /^(Manage remotes|管理远程|Remotes verwalten)$/ }).click();
    await expect(window(page)).toContainText('online-shop.git');
    await check(page, `${ui}-${prefix}-g-remotes`);
    await page.keyboard.press('Escape');

    await page.keyboard.press('Control+`');
    await expect(page.locator('.terminal .xterm')).toBeVisible();
    await check(page, `${ui}-${prefix}-h-terminal`);
  });

  // What plays in the guide is looked at in `film.spec`.
  test(`the guide and its tour look right: ${title}`, async ({ page, world, ui }) => {
    await start(page, world, look, { guide_done: false });
    await expect(window(page)).toBeVisible();
    await check(page, `${ui}-${prefix}-i-welcome`);
    await throughFilm(page);
    const next = page.locator('.guide-place ~ button').last();
    await check(page, `${ui}-${prefix}-j-projects`);
    await next.click();
    await check(page, `${ui}-${prefix}-k-ready`);
    await page.locator('.guide-checks li').first().getByRole('button').click();
    const tour = page.locator('.tour');
    await expect(tour).toBeVisible();
    await check(page, `${ui}-${prefix}-k-tour`);
    while (await tour.isVisible()) {
      const button = tour.getByRole('button').last();
      const text = await tour.locator('h2').textContent();
      await button.click();
      await expect(async () => {
        const now = (await tour.isVisible()) ? await tour.locator('h2').textContent({ timeout: 200 }) : null;
        expect(now).not.toBe(text);
      }).toPass();
      if (await tour.isVisible()) {
        // The card never leaves the window, wherever the light is.
        const box = (await tour.locator('.tour__card').boundingBox())!;
        expect(box.x).toBeGreaterThanOrEqual(0);
        expect(box.x + box.width).toBeLessThanOrEqual(look.width);
        expect(box.y).toBeGreaterThanOrEqual(0);
        expect(box.y + box.height).toBeLessThanOrEqual(860);
      }
    }
    await next.click();
    await expect(page.locator('dialog[open]')).toHaveCount(0);
  });

  test(`board and conversation look right: ${title}`, async ({ page, world, ui }) => {
    await start(page, world, look);
    await view(page, 'board');
    const card = page.locator('.board').getByRole('button', { name: /^Single sign-on/ });
    await expect(card).toBeVisible();
    await check(page, `${ui}-${prefix}-m-board`);
    if (ui === 'glass' && look.width >= 1180) {
      await page.locator('[data-tour~=ask]').click();
      await check(page, `${ui}-${prefix}-n-ask`);
      await page.locator('[data-tour~=ask]').click();
    }
    await card.click();
    // What was said has the whole width, and the buttons stand below it.
    const talks = page.locator('.card-talks');
    await expect(talks).toBeVisible();
    const [whole, said, ways] = await Promise.all(['li', '.prose', 'button'].map((part) => talks.locator(part).first().boundingBox()));
    expect(said!.width).toBeGreaterThanOrEqual(whole!.width - 1);
    expect(ways!.y).toBeGreaterThanOrEqual(said!.y + said!.height);
    expect(ways!.x).toBeLessThanOrEqual(said!.x + 1);
    await check(page, `${ui}-${prefix}-o-card`);
    await window(page)
      .getByRole('button', { name: /^(Go on talking|接着说|Weiterreden)/ })
      .click();
    await check(page, `${ui}-${prefix}-p-where`);
    await window(page)
      .getByText(/^(Read it here|在这里阅读|Hier lesen)$/)
      .click();
    await window(page)
      .getByRole('button', { name: /^(Next|下一步|Weiter)$/ })
      .click();
    await expect(page.locator('.talk')).toBeVisible();
    await check(page, `${ui}-${prefix}-q-talk`);
  });
}
