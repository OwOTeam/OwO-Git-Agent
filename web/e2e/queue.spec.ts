import { readFileSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { QueueView } from '../src/api/queue';
import { check, colourOf, settled } from './checks';
import { agree, call, expect, open, openView, speak, test, type World } from './world';

const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');
const LONG = ['cargo', 'test', '--workspace', '--features', 'everything,with-a-very-long-name-that-nobody-wants-to-shorten', '--', '--skip', 'slow'];

/** It looks every five seconds, and a busy computer needs a while to start a program. */
const patient = { timeout: 20_000 };
const mark = (page: Page) => page.getByRole('button', { name: /^Queue:/ });
const line = (page: Page) => page.getByRole('dialog', { name: 'Queue' });
const rows = (page: Page) => line(page).getByRole('list', { name: 'Queue' }).getByRole('listitem');

function project(world: World, name: string) {
  const repo = world.repo(name);
  repo.write('menu.txt', 'soup\n');
  repo.commit('feat: start');
  return repo;
}

/** One runs and two wait, of two projects. */
async function lineUp(page: Page, world: World) {
  const [shop, site] = [project(world, 'shop'), project(world, 'a-website-with-a-long-name')];
  const cargo = world.tool('cargo');
  world.tool('npm');
  await open(page, world, [shop, site]);
  await expect(mark(page)).toHaveCount(0);
  const count = async (wanted: number) =>
    expect.poll(async () => (await call(page, 'GET', '/queue')).entries.length, patient).toBe(wanted);
  const build = world.queue(site, 'npm', 'run', 'build');
  await count(1);
  const tests = world.queue(shop, ...LONG);
  await count(2);
  const deploy = world.queue(site, 'npm', 'run', 'deploy');
  await count(3);
  return { build, tests, deploy, cargo };
}

test('shows who waits, and lets them jump, wait or leave', async ({ page, world, ui }) => {
  const { build, tests, deploy, cargo } = await lineUp(page, world);
  await expect(mark(page)).toHaveAccessibleName('Queue: 1 running, 2 waiting', patient);
  await mark(page).click();
  await expect(rows(page)).toHaveCount(3);
  await expect(rows(page).nth(0)).toContainText('npm run build');
  await expect(rows(page).nth(0)).toContainText('a-website-with-a-long-name · main · Terminal');
  await expect(rows(page).nth(0)).toContainText('Running for less than a minute');
  await expect(rows(page).nth(1)).toContainText('1 before it');
  expect(await colourOf(rows(page).nth(1).getByText('Waiting', { exact: true }))).toBe('grey');
  await check(page, `${ui}-queue`);

  // The last one goes first, and the one that was next has two before it.
  await line(page).getByRole('button', { name: 'Run it next: npm run deploy' }).click();
  await expect(rows(page).nth(1)).toContainText('npm run deploy');
  await expect(rows(page).nth(1)).toContainText('You put it first');
  await expect(rows(page).nth(2)).toContainText('2 before it');
  await line(page).getByRole('button', { name: 'Cancel: npm run deploy' }).click();
  await expect(rows(page)).toHaveCount(2);
  expect(await deploy).toBe(125);

  // What runs loses its work, so that is asked before.
  await line(page).getByRole('button', { name: 'Pause' }).click();
  await expect(line(page)).toContainText('nothing new starts');
  await line(page).getByRole('button', { name: 'Stop: npm run build' }).click();
  await expect(page.getByRole('dialog', { name: 'Stop this command?' })).toContainText('npm run build');
  await agree(page, 'Stop');
  expect(await build).toBe(125);
  // Nobody runs, but it still waits.
  await expect(rows(page)).toHaveCount(1);
  await expect(rows(page)).toContainText('Next in line');
  await check(page, `${ui}-queue-paused`);
  await line(page).getByRole('button', { name: 'Resume' }).click();
  await expect(rows(page)).toContainText('Running for', patient);
  cargo.end();
  expect(await tests).toBe(0);
  await expect(line(page)).toContainText('Nothing is running or waiting', patient);
  await page.keyboard.press('Escape');
  await expect(mark(page)).toHaveCount(0, patient);
});

/** Two hours are too long for a test, and a program that waits does not believe a file that says so. */
async function secondIsOverdue(page: Page) {
  await page.route('**/api/v1/queue', async (route) => {
    if (route.request().method() !== 'GET') return route.continue();
    const response = await route.fetch();
    const view: QueueView = await response.json();
    const entries = view.entries.map((entry, at) => ({ ...entry, overdue: at === 1 }));
    return route.fulfill({ response, json: { ...view, entries } });
  });
}

test('reads well in every size, colour and language', async ({ page, world, ui }) => {
  await lineUp(page, world);
  await secondIsOverdue(page);
  const reasons = {
    en: 'Waited 2 hours, so it goes before others as important',
    de: 'Wartet seit 2 Stunden, daher vor allen gleich wichtigen',
    'zh-CN': '等满 2 小时了，排在同样急的前面',
  };
  const looks = [
    { width: 1360, scheme: 'dark', language: 'en' },
    { width: 860, scheme: 'light', language: 'de' },
    { width: 860, scheme: 'dark', language: 'zh-CN' },
    { width: 320, scheme: 'light', language: 'zh-CN' },
    { width: 320, scheme: 'dark', language: 'de' },
  ] as const;
  for (const { width, scheme, language } of looks) {
    await page.setViewportSize({ width: 1360, height: 860 });
    await page.emulateMedia({ colorScheme: scheme });
    await speak(page, language);
    const name = { en: /^Queue:/, de: /^Warteschlange:/, 'zh-CN': /^排队:/ }[language];
    const button = page.getByRole('button', { name });
    await expect(button).toBeVisible(patient);
    await page.setViewportSize({ width, height: 860 });
    // In a narrow window the projects are behind a button.
    const show = { en: 'Show projects', de: 'Projekte anzeigen', 'zh-CN': '显示项目列表' }[language];
    await settled(page);
    if (await button.isHidden()) await page.getByRole('button', { name: show }).first().click();
    await expect(button).toBeInViewport();
    await check(page, `${ui}-queue-side-${width}-${scheme}`);
    await button.click();
    const items = page.getByRole('dialog').getByRole('listitem');
    await expect(items).toHaveCount(3);
    await expect(items.filter({ hasText: reasons[language] })).toHaveCount(1);
    await expect(items.nth(1)).toContainText(reasons[language]);
    await check(page, `${ui}-queue-${width}-${scheme}`);
  }
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});

/** Two hours are too long for a test, so the start is put back. */
function runsForHours(world: World) {
  const file = join(world.folder, 'home/queue/queue.json');
  const queue = JSON.parse(readFileSync(file, 'utf8'));
  queue.content.tickets[0].started_at -= 3 * 3600;
  queue.content.tickets[0].gave_way = true;
  writeFileSync(`${file}.new`, JSON.stringify(queue));
  renameSync(`${file}.new`, file);
}

test('says when something runs for so long that nobody waits for it any more', async ({ page, world, ui }) => {
  const { build } = await lineUp(page, world);
  runsForHours(world);
  await expect(mark(page)).toHaveAccessibleName('Queue: 2 running, 1 waiting', patient);
  await mark(page).click();
  const long = rows(page).nth(0);
  await expect(long).toContainText('Running for 3 h 0 min, the others no longer wait for it');
  expect(await colourOf(long.getByText('Long run', { exact: true }))).toBe('orange');
  await check(page, `${ui}-queue-long`);
  // It is still up to the user to end it.
  await line(page).getByRole('button', { name: 'Stop: npm run build' }).click();
  await agree(page, 'Stop');
  expect(await build).toBe(125);
});

test('stays beside the projects when the list is folded', async ({ page, world, ui }) => {
  test.skip(ui !== 'classic', 'the glass interface hides the whole list');
  await lineUp(page, world);
  await page.getByRole('button', { name: 'Fold the project list' }).click();
  await expect(mark(page)).toBeVisible(patient);
  await check(page, `${ui}-queue-folded`);
  await mark(page).press('Enter');
  await expect(rows(page)).toHaveCount(3);
});

test('is set up in the settings', async ({ page, world, ui }) => {
  await open(page, world, [project(world, 'shop')]);
  await page.getByRole('button', { name: 'Settings', exact: true }).first().click();
  const places = page.getByRole('combobox', { name: 'Run at once, at most' });
  await expect(places).toHaveValue('1');
  await places.selectOption('3');
  await expect.poll(async () => (await call(page, 'GET', '/queue')).places).toBe(3);
  await places.scrollIntoViewIfNeeded();
  await check(page, `${ui}-queue-settings`);
  await page.getByRole('button', { name: 'Show the queue' }).click();
  await expect(line(page)).toContainText('Nothing is running or waiting');
  await expect(line(page)).toContainText('owo-git-agent queue -- <command>');
  await check(page, `${ui}-queue-empty`);
  await page.keyboard.press('Escape');
  await expect(places).toBeVisible();
});

test('the check of a task waits for its turn, and says so', async ({ page, world, ui }) => {
  world.env.OWO_GIT_AGENT_CODEX = join(AGENTS, 'codex');
  const repo = project(world, 'shop');
  const build = world.tool('build-all');
  await open(page, world, [repo]);
  const { projects } = await call(page, 'GET', '/projects');
  await call(page, 'PUT', `/projects/${projects[0].id}`, { ...projects[0], ai_policy: 'allow', agent_policy: 'allow' });
  void world.queue(repo, 'build-all');
  await expect.poll(async () => (await call(page, 'GET', '/queue')).entries.length, patient).toBe(1);
  const wish = { agent: 'codex', permission: 'auto', tree: false, push: false, model: null, text: 'make something' };
  await call(page, 'POST', `/projects/${projects[0].id}/tasks`, { ...wish, check: { command: 'true', rounds: 0 } });
  await page.reload();
  await openView(page, 'Tasks');
  await page.getByRole('button', { name: /make something/ }).first().click();
  await expect(page.getByText('The check has not started yet. 1 before it')).toBeVisible(patient);
  await expect(page.locator('.task__check').getByText('Waiting', { exact: true })).toBeVisible();
  await check(page, `${ui}-queue-task`);
  await page.locator('.task').getByRole('button', { name: 'Show the queue' }).click();
  await expect(rows(page).nth(1)).toContainText('shop · main · Check of a task');
  await page.keyboard.press('Escape');
  build.end();
  await expect(page.locator('.task__check').getByText('passed', { exact: true })).toBeVisible(patient);
  await expect(page.getByText('The check has not started yet.')).toHaveCount(0);
});
