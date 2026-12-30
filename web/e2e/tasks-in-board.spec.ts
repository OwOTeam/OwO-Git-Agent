import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { Desk, DesksView } from '../src/api/desks';
import type { Task, TaskSummary } from '../src/api/taskTypes';
import { parts } from './atWork';
import { check } from './checks';
import { hosted, signedIn } from './hub';
import { test } from './outside';
import { permit, pickModel } from './taskBox';
import { talk } from './talks';
import { call, expect, open, openBoardPart, openTasks, openView, speak, type World } from './world';

const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');
const option = (page: Page, part: string) => page.locator(`[data-tour="board-part-${part}"]`);
const draft = (page: Page) => page.getByRole('textbox', { name: 'What should be done?' });
const boardTab = (page: Page) => page.getByRole('tab', { name: 'Board', exact: true });

function shop(world: World) {
  const repo = world.repo('shop');
  repo.write('greeting.ts', "export const greeting = 'Hi';\n");
  repo.commit('feat: start');
  return repo;
}

async function projectIn(page: Page) {
  const { projects: [project] } = await call(page, 'GET', '/projects');
  return project;
}

async function legacyTasks(page: Page, project: string) {
  await page.evaluate((id) => dispatchEvent(new CustomEvent('owo-open-tab', { detail: { project: id, tab: 'tasks' } })), project);
}

test('the legacy Tasks destination bypasses board reads and leaves the saved starting page alone', async ({ page, world }) => {
  await open(page, world, [shop(world)]);
  const { id } = await projectIn(page);
  const stored = `owo-board-part:${id}`;
  await page.evaluate((key) => localStorage.setItem(key, 'desks'), stored);
  await page.reload();
  const reads: string[] = [];
  page.on('request', (request) => {
    const path = new URL(request.url()).pathname;
    if (path.endsWith('/talk-sources') || path.includes(`/projects/${id}/board`)) reads.push(path);
  });
  await expect(boardTab(page)).toBeVisible();
  await legacyTasks(page, id);
  await expect(option(page, 'tasks')).toHaveAttribute('aria-pressed', 'true');
  await draft(page).fill('Keep this draft');
  expect(reads).toEqual([]);
  expect(await page.evaluate((key) => localStorage.getItem(key), stored)).toBe('desks');

  await openView(page, 'Changes');
  await openView(page, 'Board');
  await expect(option(page, 'desks')).toHaveAttribute('aria-pressed', 'true');
  await option(page, 'tasks').click();
  await expect(draft(page)).toHaveValue('Keep this draft');
  await option(page, 'cards').click();
  await option(page, 'tasks').click();
  await expect(draft(page)).toHaveValue('Keep this draft');
  await page.reload();
  await openView(page, 'Board');
  await expect(option(page, 'tasks')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByRole('tab', { name: 'Tasks', exact: true })).toHaveCount(0);
});

test('both a loading board and a broken board let you switch to Tasks', async ({ page, world }) => {
  await open(page, world, [shop(world)]);
  const { id } = await projectIn(page);
  let release = () => {};
  const wait = new Promise<void>((done) => { release = done; });
  await page.route(`**/api/v1/projects/${id}/board`, async (route) => {
    await wait;
    await route.fulfill({ status: 503, json: { code: 'unexpected' } });
  });
  await page.route(`**/api/v1/projects/${id}/board/scan`, (route) =>
    route.fulfill({ status: 503, json: { code: 'unexpected' } }));
  try {
    await openView(page, 'Board');
    await expect(parts(page).getByRole('button')).toHaveCount(4);
    await option(page, 'tasks').click();
    await expect(draft(page)).toBeVisible();
  } finally {
    release();
  }
  await option(page, 'cards').click();
  await expect(page.getByRole('button', { name: 'Try again', exact: true })).toBeVisible();
  await option(page, 'tasks').click();
  await expect(draft(page)).toBeVisible();
});

test('with conversation reading undecided you can dispatch, approve and review a task', async ({ page, world, ui }) => {
  world.env.OWO_GIT_AGENT_CLAUDE = join(AGENTS, 'claude');
  const repo = shop(world);
  talk(world, repo, 'sample', { title: 'Another conversation', request: 'Read this later' });
  await open(page, world, [repo]);
  const project = await projectIn(page);
  await call(page, 'PUT', `/projects/${project.id}`, { ...project, agent_policy: 'allow' });
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, read_claude: null, read_codex: null });
  await page.reload();

  await openView(page, 'Board');
  await expect(page.getByRole('dialog', { name: 'May this program read the AI conversations on this computer?' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByText('Choose which conversations to read')).toBeVisible();
  await check(page, `${ui}-tasks-board-gate`);
  await option(page, 'tasks').click();
  await draft(page).fill('Please greet people');
  await pickModel(page, 'Claude Code');
  await permit(page, 'Ask me');
  await page.getByRole('button', { name: 'Start task', exact: true }).click();

  const allow = page.getByRole('alert').getByRole('button', { name: 'Allow', exact: true });
  await expect(allow).toBeVisible();
  await expect(option(page, 'tasks')).toHaveAccessibleDescription('1 task needs your attention');
  await allow.click();
  await expect(page.getByText('Ready to review').first()).toBeVisible();
  await expect(boardTab(page)).toHaveAccessibleDescription('1 task needs your attention');
  await page.getByRole('button', { name: 'Accept' }).click();
  await expect(page.getByText('Accepted. The changes are waiting to be committed.')).toBeVisible();
  await expect(boardTab(page).locator('.waiting-tasks')).toHaveCount(0);
  expect(await call(page, 'GET', '/settings')).toMatchObject({ read_claude: null, read_codex: null });
});

test('a keyboard card menu, card details, and a desk task link lead to the right task', async ({ page, world }) => {
  await open(page, world, [shop(world)]);
  const { id } = await projectIn(page);
  const base = `/projects/${id}`;
  await call(page, 'POST', `${base}/board/cards`, { title: 'Update the greeting', note: 'For the shop', stage: 'planned' });
  await openView(page, 'Board');
  const card = page.locator('.card-open').filter({ hasText: 'Update the greeting' });
  await card.press('Shift+F10');
  await page.getByRole('menuitem', { name: 'Give to an agent' }).press('Enter');
  await expect(option(page, 'tasks')).toHaveAttribute('aria-pressed', 'true');
  await expect(draft(page)).toHaveValue('Update the greeting\n\nFor the shop');
  expect(await page.evaluate((key) => localStorage.getItem(key), `owo-board-part:${id}`)).toBeNull();

  const task = summary('a123', 'Check the greeting', 'ready');
  await mockTasks(page, id, () => [task]);
  await openBoardPart(page, 'desks');
  await page.locator('.desks').getByRole('button', { name: /^Check the greeting/ }).click();
  await expect(option(page, 'tasks')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByRole('heading', { name: 'Check the greeting' })).toBeVisible();

  const board = await call(page, 'GET', `${base}/board`);
  const linked = board.cards.map((one: { title: string; workers: unknown[] }) =>
    one.title === 'Update the greeting' ? {
      ...one,
      workers: [{ agent: 'codex', task: task.id, talk: 'review', title: task.title, model: null, at: task.updated_at, claimed: true }],
    } : one);
  // The page reads the conversations again as soon as the cards are back.
  for (const path of ['board', 'board/scan']) await page.route(`**/api/v1${base}/${path}`, (route) => route.fulfill({ json: { ...board, cards: linked } }));
  await openBoardPart(page, 'cards');
  await card.click();
  await page.getByRole('dialog').getByRole('button', { name: 'Show the task' }).click();
  await expect(page.getByRole('heading', { name: 'Check the greeting' })).toBeVisible();
  await openBoardPart(page, 'cards');
  await card.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Show the task' }).click();
  await expect(page.getByRole('heading', { name: 'Check the greeting' })).toBeVisible();

  const desk: Desk = {
    agent: 'codex', id: 'review', title: 'Review at the desk', before: [], role: null, is_helper: false, chief: null,
    leads: false, below: 0, model: null, folder: '', branch: null, asked: [], items: [], live: false,
    spells: [{ from: Math.floor(Date.now() / 1000) - 60, to: null, state: 'working', doing: { kind: 'thinks' }, step: null, steps: null }],
  };
  const room: DesksView = { project: id, desks: [desk], events: [], needs: [], followed: false };
  await page.route(`**/api/v1${base}/board/desks?*`, (route) => route.fulfill({ json: room }));
  await page.route(`**/api/v1${base}/board/desks/codex/review?*`, (route) =>
    route.fulfill({ json: { task: task.title, said: [], letters: {}, commits: [], jobs_unsaid: false } }));
  await page.evaluate(() => localStorage.setItem('owo-desks-view', 'flat'));
  await openBoardPart(page, 'desks');
  await page.getByRole('button', { name: 'Review at the desk', exact: true }).click();
  await page.locator('.desk-card__body').getByRole('button', { name: 'Show the task' }).click();
  await expect(page.getByRole('heading', { name: 'Check the greeting' })).toBeVisible();
});

test('whoever comes back from the tasks sees a board that was read again', async ({ page, world }) => {
  await open(page, world, [shop(world)]);
  const { id } = await projectIn(page);
  let reads = 0;
  page.on('request', (request) => {
    if (request.url().endsWith(`/projects/${id}/board/scan`)) reads += 1;
  });
  await openBoardPart(page, 'cards');
  await expect.poll(() => reads).toBe(1);
  await openTasks(page);
  await call(page, 'POST', `/projects/${id}/board/cards`, { title: 'Written meanwhile', note: '', stage: 'planned' });
  await openBoardPart(page, 'cards');
  await expect(page.locator('.card-open').filter({ hasText: 'Written meanwhile' })).toBeVisible();
  await expect.poll(() => reads).toBe(2);
  // The conversations and the desks belong to the same board.
  await openBoardPart(page, 'talks');
  await openBoardPart(page, 'cards');
  expect(reads).toBe(2);
});

test('the failed CI and Issue actions open Tasks with their own text', async ({ page, world, outside }) => {
  expect(outside.hub.rerun).toBe(false);
  signedIn(world);
  const bare = hosted(world, 'shop');
  const repo = shop(world);
  repo.write('.github/workflows/ci.yml', 'on: push\n');
  repo.commit('ci: add workflow');
  repo.git('remote', 'add', 'origin', 'git@github.com:ann/shop.git');
  repo.git('push', '-q', bare.path, 'main');
  repo.git('fetch', '-q', bare.path, 'main:refs/remotes/origin/main');
  await open(page, world, [repo]);
  await openView(page, 'GitHub');
  await page.getByRole('button', { name: 'Let an agent fix it' }).click();
  await expect(option(page, 'tasks')).toHaveAttribute('aria-pressed', 'true');
  await expect(draft(page)).toHaveValue(/All checks \(Linux\) \(1\)/);
  await openView(page, 'GitHub');
  await page.getByRole('group', { name: 'Parts of GitHub' }).getByRole('button', { name: 'Issues' }).click();
  await page.getByRole('button', { name: 'Give to an agent' }).click();
  await expect(option(page, 'tasks')).toHaveAttribute('aria-pressed', 'true');
  await expect(draft(page)).toHaveValue(/issue #7/);
});

function summary(id: string, title: string, state: TaskSummary['state']): TaskSummary {
  return { id, title, state, agent: 'codex', updated_at: new Date().toISOString(), branch: null,
    route: { model: 'fixture', provider: 'ollama' }, provider_name: 'Ollama' };
}

async function mockTasks(page: Page, id: string, summaries: () => TaskSummary[]) {
  const base = `**/api/v1/projects/${id}/tasks`;
  await page.route(base, (route) => route.fulfill({ json: summaries() }));
  for (const summary of summaries()) {
    await page.route(`${base}/${summary.id}`, (route) => {
      // One that is gone from the list can still be asked for once.
      const current = summaries().find(({ id }) => id === summary.id) ?? summary;
      const task: Task = {
        ...current, created_at: current.updated_at, permission: 'manual', push: false, model: null, tree: null, conversation: null,
        beginning: { files: 'a', head: null, branch: null }, steps: [],
        tokens: { input: 0, cached: 0, cache_write: 0, output: 0 }, check: null, tries: 0,
      };
      return route.fulfill({ json: task });
    });
    await page.route(`${base}/${summary.id}/changes`, (route) => route.fulfill({ json: { now: 'a', files: [] } }));
  }
}

for (const width of [860, 1360]) {
  test(`four readable board choices and both counts at ${width}px`, async ({ page, world, ui }) => {
    await page.setViewportSize({ width, height: 900 });
    await open(page, world, [shop(world)]);
    const { id } = await projectIn(page);
    let tasks = [summary('a123', 'Freigabe prüfen', 'asking'), summary('a124', 'Ergebnis prüfen', 'ready'), summary('a125', 'Läuft weiter', 'working')];
    await mockTasks(page, id, () => tasks);
    await speak(page, 'de');
    await expect(boardTab(page)).toHaveAccessibleDescription('2 Aufgaben warten auf dich');
    await openView(page, 'Board');
    const buttons = page.getByRole('group', { name: 'Was das Board zeigt' }).getByRole('button');
    await expect(buttons).toHaveCount(4);
    expect(await buttons.evaluateAll((items) => items.map((item) => item.getAttribute('data-tour'))))
      .toEqual(['board-part-cards', 'board-part-tasks', 'board-part-talks', 'board-part-desks']);
    await expect(option(page, 'tasks')).toHaveAccessibleDescription('2 Aufgaben warten auf dich');
    await expect(option(page, 'tasks').locator('.waiting-tasks')).toHaveText('2');
    await expect(boardTab(page).locator('.waiting-tasks')).toHaveText('2');

    await buttons.first().focus();
    for (const [at, part] of ['cards', 'tasks', 'talks', 'desks'].entries()) {
      if (at) await page.keyboard.press('Tab');
      await expect(option(page, part)).toBeFocused();
      await page.keyboard.press('Enter');
      await expect(option(page, part)).toHaveAttribute('aria-pressed', 'true');
      await expect(option(page, part)).toBeFocused();
    }
    await openTasks(page);
    if (ui === 'glass' && width === 860) {
      const task = page.getByRole('list', { name: 'Aufgaben' }).getByRole('button', { name: /^Freigabe prüfen/ });
      await task.click();
      await expect(page.getByRole('heading', { name: 'Freigabe prüfen' })).toBeVisible();
      await expect(option(page, 'tasks')).toBeVisible();
      await page.getByRole('button', { name: 'Zurück', exact: true }).click();
      await expect(task).toBeVisible();
    }
    // The list begins where the choices above it begin.
    const left = async (one: ReturnType<Page['locator']>) => (await one.boundingBox())!.x;
    const first = page.getByRole('button', { name: 'Neue Aufgabe', exact: true });
    if (ui === 'glass') expect(Math.abs((await left(first)) - (await left(page.locator('.board-parts'))))).toBeLessThanOrEqual(1);
    const row = page.locator('.board-parts');
    await expect.poll(() => row.evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(1);
    expect(new Set(await buttons.evaluateAll((items) => items.map((item) => item.getBoundingClientRect().top))).size).toBe(1);

    for (const colorScheme of ['light', 'dark'] as const) {
      await page.emulateMedia({ colorScheme });
      await check(page, `${ui}-tasks-in-board-de-${width}-${colorScheme}`);
    }

    tasks = tasks.filter(({ state }) => state === 'working');
    await expect(boardTab(page).locator('.waiting-tasks')).toHaveCount(0);
    await expect(option(page, 'tasks').locator('.waiting-tasks')).toHaveCount(0);
  });
}
