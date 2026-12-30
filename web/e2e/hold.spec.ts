import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check, colourOf, settled } from './checks';
import { COMMIT, agree, begin, no, runs, settingsOf, shop, stopAll, withHooks, window } from './holds';
import { widths } from './phones';
import { call, expect, open, openView, test, type Repo } from './world';
import { desks } from './workshop';

test.beforeEach(({ world }) => withHooks(world));
test.afterEach(stopAll);

const log = (repo: Repo) => repo.git('log', '--format=%s').trim();

async function services(page: Page) {
  await page.getByRole('button', { name: 'Settings', exact: true }).first().click();
  await page.getByRole('tab', { name: 'AI services' }).click();
}

/**
 * The settings ask how much is left of each plan, and both stand-ins have used
 * up most of their week. The messages about that have their one place, above
 * every window, and stay until somebody closes them.
 */
const warnings = (page: Page) => page.locator('.toast, .notice').filter({ hasText: /1[25]\s?%/ });

async function closeWarnings(page: Page, count = 2) {
  // A program is started for each of them, which takes its time on a busy computer.
  await expect(warnings(page)).toHaveCount(count, { timeout: 20_000 });
  // The place of the upper one is kept as long as there is one below it.
  for (let left = count - 1; left >= 0; left--) {
    await warnings(page).last().getByRole('button').last().click();
    await expect(warnings(page)).toHaveCount(left);
  }
}

test('says what waiting means before anybody has to wait', async ({ page, world, ui }) => {
  await open(page, world, [shop(world)]);
  await services(page);
  const list = page.getByRole('list', { name: 'Ask me before agents outside use Git' });
  const claude = list.getByRole('listitem').filter({ hasText: 'Claude Code' });
  await expect(claude).toContainText('Does not ask');
  await expect(page.getByText('Git commands inside scripts are not held.').first()).toBeVisible();
  await expect(warnings(page)).toHaveCount(2);
  await page.waitForTimeout(1100); // Let the two warnings become older than the next window.
  await claude.getByRole('button', { name: 'Connect Claude Code for questions…' }).click();
  const asked = page.getByRole('dialog', { name: 'Let Claude Code ask you first' });
  await expect(asked).toContainText(settingsOf(world));
  await expect(asked.getByRole('region', { name: 'What is added' })).toContainText('agent-hold claude');
  await expect(warnings(page)).toHaveCount(0);
  await settled(page);
  if (process.env.SCREENSHOTS) await page.screenshot({ path: `${process.env.SCREENSHOTS}/${ui}-hold-warnings.png` });
  await asked.getByRole('button', { name: 'Write it and connect' }).click();
  await expect(asked).toBeHidden();
  await closeWarnings(page);
  await expect(claude).toContainText('Asks you first');
  // The other hook has a switch of its own.
  expect(readFileSync(settingsOf(world), 'utf8')).not.toContain('agent-step');

  const projects = page.getByRole('region', { name: 'Projects where you are asked' });
  await expect(projects).toContainText('None yet');
  const { projects: known } = await call(page, 'GET', '/projects');
  const select = page.getByLabel('Add a project');
  const question = page.getByRole('alertdialog').or(page.getByRole('dialog', { name: 'Ask you before Git in “shop”?' }));
  await select.selectOption(known[0].id);
  await expect(question).toContainText('for up to 10 minutes');
  await expect(question).toContainText('nobody answers, that counts as “no”');
  await expect(question).toContainText('While this program is closed');
  await question.getByRole('button', { name: 'Cancel' }).click();
  await expect(projects).toContainText('None yet');
  await select.selectOption(known[0].id);
  await question.getByRole('button', { name: 'Ask me' }).click();
  await expect(projects.getByRole('listitem')).toHaveText(/shop/);
  // It is the only one, so there is nothing left to add.
  await expect(select).toHaveCount(0);

  await projects.getByRole('button', { name: 'Stop asking in “shop”' }).click();
  await expect(projects).toContainText('None yet');
  await claude.getByRole('button', { name: 'Disconnect Claude Code from questions' }).click();
  await expect(claude).toContainText('Does not ask');
  expect(readFileSync(settingsOf(world), 'utf8')).toBe('{}\n');
});

test('the agent waits, and runs the line itself after a yes', async ({ page, world }) => {
  const repo = await begin(page, world);
  const { told } = runs(world, repo, COMMIT);
  await expect(window(page)).toBeVisible();
  await expect(window(page)).toContainText(COMMIT);
  await expect(window(page)).toContainText('shop');
  await expect(window(page)).toContainText('the agent runs it in its own terminal');
  // Every command is asked about, and there is nothing to switch that off here.
  await expect(window(page).getByRole('button', { name: 'No, and don’t ask again' })).toHaveCount(0);
  await expect(no(page)).toBeFocused();
  await agree(page).click();
  expect((await told).decision).toBe('allow');
  // Not this program.
  expect(log(repo)).toBe('feat: start');
  repo.git('add', '-A');
  repo.git('commit', '-q', '-m', 'fix: price');
  await expect(window(page)).toBeHidden();
  await expect(page.getByText('You agreed, and the agent goes on in shop: Commit')).toBeVisible();
  // The page looks again a little later.
  await expect(page.getByText('Nothing to commit')).toBeVisible();
});

test('a no says why, and what only looks does not wait', async ({ page, world }) => {
  const repo = await begin(page, world);
  expect((await runs(world, repo, 'git status && git log | head -3').told).decision).toBeNull();
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  const { told } = runs(world, repo, `${COMMIT} && npm publish`);
  await expect(window(page)).toContainText('It starts other programs, too.');
  await window(page).getByRole('textbox', { name: 'Why not' }).fill('Say which price');
  await no(page).click();
  const { decision, reason } = await told;
  expect(decision).toBe('deny');
  expect(reason).toContain('They wrote: "Say which price"');

  // The preview ends where something reaches others, and says so.
  repo.git('remote', 'add', 'origin', join(world.folder, 'nowhere.git'));
  const second = runs(world, repo, `${COMMIT} && git push origin main`);
  await expect(window(page).getByRole('region', { name: 'This runs afterwards and is not in the preview:' })).toContainText('git push origin main');
  await expect(window(page)).toContainText('Once it is pushed, others can see it.');
  // The agent is stopped in its own terminal.
  second.stop();
  await expect(window(page)).toBeHidden({ timeout: 10_000 });
  await expect(page.getByText('The agent no longer waits, so nothing was done in shop: Push')).toBeVisible();

  await services(page);
  await page.getByRole('button', { name: 'Show the list' }).click();
  const list = page.getByRole('dialog', { name: 'Agents that use this program' });
  await list.locator('.visits__groups summary').first().click();
  await expect(list.getByText('You said no').first()).toBeVisible();
  await expect(list.getByRole('region', { name: 'Projects where you are asked' })).toContainText('shop');
});

test('what ran while the program was closed is listed once', async ({ page, world }) => {
  const repo = await begin(page, world);
  await world.close();
  expect((await runs(world, repo, COMMIT).told).decision).toBeNull();
  // It was about nothing that changes something.
  expect((await runs(world, repo, 'git status').told).decision).toBeNull();
  await page.goto(await world.start());
  const missed = page.getByRole('dialog', { name: 'Git ran without asking you' });
  await expect(missed.getByRole('listitem')).toHaveCount(1);
  await expect(missed.getByRole('listitem')).toContainText('shop');
  await expect(missed.getByRole('listitem')).toContainText('Claude Code · Stage files · Commit');
  // What it said is kept nowhere.
  await expect(missed).not.toContainText('price');
  await missed.getByRole('button', { name: 'Got it' }).click();
  await expect(missed).toBeHidden();
  expect(await call(page, 'GET', '/agents/missed')).toEqual([]);
  await page.reload();
  await expect(page.getByRole('button', { name: 'Settings', exact: true }).first()).toBeVisible();
  await expect(missed).toHaveCount(0);
});

test('the desks have the switch as well', async ({ page, world }) => {
  await desks(page, world);
  const knob = page.getByRole('switch', { name: 'Ask before Git' });
  await expect(knob).not.toBeChecked();
  await knob.click();
  await page.getByRole('button', { name: 'Ask me' }).click();
  await expect(knob).toBeChecked();
  // Nobody would ask yet, and the page says so.
  await expect(page.getByText('No agent is connected, so nobody asks you.')).toBeVisible();
  await page.getByRole('button', { name: 'Connect one in the settings' }).click();
  const target = page.getByRole('region', { name: 'Ask me before agents outside use Git' });
  await expect(target).toBeFocused();
  await expect(target.getByRole('heading').first()).toBeInViewport();
  await expect(target).toHaveClass(/settings-target/);
  await expect(target).not.toHaveClass(/settings-target/);
  await page.keyboard.press('Escape');
  await call(page, 'PUT', '/agents/claude/hold', { on: true });
  // A project begins with its changes again.
  await page.reload();
  await openView(page, 'Board');
  await expect(page.getByText('No answer counts as “no”.')).toBeVisible();
  await knob.click();
  await expect(knob).not.toBeChecked();
  expect(await call(page, 'GET', '/agents/hooks')).toMatchObject({ held: [] });
});

const WORDS = {
  en: { projects: 'Show projects', settings: 'Settings', section: 'AI services', connect: 'Connect Codex for questions…', write: 'Write it and connect', title: 'Ask me before agents outside use Git', add: 'Add a project', on: 'Asks you first', knob: 'Ask before Git', missed: 'Git ran without asking you' },
  'zh-CN': { projects: '显示项目列表', settings: '设置', section: 'AI 服务', connect: '接上 Codex 的提问…', write: '写入并接上', title: '外部的智能体用 Git 之前先问我', add: '添加项目', on: '会先问你', knob: '用 Git 之前先问我', missed: '没问你就运行了的 Git' },
  de: { projects: 'Projekte anzeigen', settings: 'Einstellungen', section: 'KI-Dienste', connect: 'Codex für Rückfragen verbinden …', write: 'Schreiben und verbinden', title: 'Mich fragen, bevor Agenten außerhalb Git nutzen', add: 'Projekt hinzufügen', on: 'Fragt dich zuerst', knob: 'Vor Git fragen', missed: 'Git lief, ohne dich zu fragen' },
};

for (const [language, theme] of [
  ['en', 'light'],
  ['zh-CN', 'light'],
  ['zh-CN', 'dark'],
  ['de', 'light'],
  ['de', 'dark'],
] as const) {
  test(`looks right at every width: ${language} ${theme}`, async ({ page, world, ui }) => {
    // Five windows at two or three widths, and all of each is checked. On a busy computer that takes a minute.
    test.slow();
    const words = WORDS[language];
    const settings = join(world.folder, 'home/settings.json');
    const saved = JSON.parse(readFileSync(settings, 'utf8'));
    writeFileSync(settings, JSON.stringify({ ...saved, content: { ...saved.content, language, theme } }));
    const dialog = page.locator('dialog[open]');
    const shots = async (name: string) => {
      for (const width of widths([1360, 860, 320])) {
        await page.setViewportSize({ width, height: 860 });
        await settled(page);
        await check(page, `${ui}-hold-${language}-${theme}-${width}-${name}`);
      }
      await page.setViewportSize({ width: 1360, height: 860 });
    };
    const repo = await begin(page, world);
    const { told } = runs(world, repo, `for file in a.txt; do git rm -q "$file"; done && ${COMMIT} && git push --force origin main && npm publish`);
    await expect(dialog).toBeVisible();
    await expect(dialog.getByRole('button', { disabled: true })).toHaveCount(0);
    await expect.poll(() => colourOf(dialog.locator('button').last())).toBe('red');
    await shots('line');
    await page.keyboard.press('Escape');
    await call(page, 'POST', `/agents/requests/${(await call(page, 'GET', '/agents/requests')).requests[0].id}`, { decision: 'no', round: 1, reason: '' });
    await told;
    const again = runs(world, repo, `${COMMIT} && git push origin main`);
    await expect(dialog).toBeVisible();
    await expect(dialog.getByRole('button', { disabled: true })).toHaveCount(0);
    await shots('several');
    again.stop();
    await expect(dialog).toHaveCount(0, { timeout: 10_000 });

    // One can come before the settings ask for the other. A window hides what was said earlier, until it closes.
    const early = await warnings(page).count();
    await closeWarnings(page, early);
    // The list of projects has made room when the window was narrow, and only comes back when it is asked for.
    if (ui === 'glass') await page.getByRole('button', { name: words.projects }).click();
    await page.getByRole('button', { name: words.settings, exact: true }).first().click();
    await page.getByRole('tab', { name: words.section }).click();
    await closeWarnings(page, 2 - early);
    await page.getByRole('button', { name: words.connect }).click();
    await shots('entries');
    await page.getByRole('button', { name: words.write }).click();
    await expect(page.getByText(words.on, { exact: true })).toHaveCount(2);
    await page.getByText(words.title).first().scrollIntoViewIfNeeded();
    await shots('settings');

    await world.close();
    await runs(world, repo, COMMIT).told;
    await runs(world, repo, 'git push origin main').told;
    await page.goto(await world.start());
    await expect(page.getByRole('dialog', { name: words.missed })).toBeVisible();
    await shots('missed');
  });

  test(`both switches fit beside the desks: ${language} ${theme}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: theme });
    await desks(page, world, language);
    await call(page, 'PUT', '/agents/claude/hold', { on: true });
    await page.getByRole('switch', { name: WORDS[language].knob }).click();
    await check(page, `${ui}-hold-desks-${language}-${theme}-question`);
    await page.getByRole('alertdialog').or(page.locator('dialog[open]')).getByRole('button').last().click();
    await expect(page.getByRole('switch', { name: WORDS[language].knob })).toBeChecked();
    for (const width of widths([1360, 860, 320])) {
      await page.setViewportSize({ width, height: 860 });
      await settled(page);
      await check(page, `${ui}-hold-desks-${language}-${theme}-${width}`);
    }
  });
}
