import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { connect, stopAgents } from './agents';
import { check, settled } from './checks';
import { onPhone, widths } from './phones';
import { call, expect, open, Repo, test, type World } from './world';

test.afterEach(stopAgents);

async function begin(page: Page, world: World, policy = 'allow') {
  const repo = world.repo('shop');
  repo.write('a.txt', 'a\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  const { projects } = await call(page, 'GET', '/projects');
  await call(page, 'PUT', `/projects/${projects[0].id}`, { ...projects[0], ai_policy: policy });
  return repo;
}

async function claude(page: Page, world: World, repo: Repo) {
  const agent = connect(page, world, repo.path);
  await agent.introduce({ name: 'claude-code', version: '2.1.0' });
  return agent;
}

const notice = (page: Page) => page.locator('.visit-notice');
const list = (page: Page) => page.getByRole('dialog', { name: 'Agents that use this program' });
const activities = (page: Page) => list(page).locator('.visits__groups > li');
const reveal = async (page: Page) => {
  const agent = activities(page).first();
  await agent.locator('summary').click();
  return agent.getByRole('listitem');
};
const pause = (page: Page) => page.getByRole('switch', { name: 'Pause outside agents' });

async function services(page: Page) {
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByRole('tab', { name: 'AI services' }).click();
}

test('says quietly which agent is here, and lists what it did', async ({ page, world }) => {
  const repo = await begin(page, world);
  const agent = await claude(page, world, repo);
  // Being connected is not worth a word.
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect(notice(page)).toHaveCount(0);

  await agent.use('project_status');
  for (let time = 0; time < 3; time++) expect((await agent.use('board')).failed).toBe(false);
  await expect(notice(page)).toContainText('Claude Code', { timeout: 10_000 });
  await expect(notice(page)).toContainText('Looking at the board of shop');
  // It only reads, so nothing asks for attention.
  await expect(page.getByRole('dialog').or(page.getByRole('alertdialog')).or(page.locator('.toast, .notice'))).toHaveCount(0);

  await notice(page).click();
  await expect(activities(page)).toHaveCount(1);
  const summary = activities(page).locator('summary');
  await expect(summary).toContainText('Looking at the board of shop');
  await expect(summary).toContainText('Here now');
  const lines = await reveal(page);
  await expect(lines).toHaveCount(2);
  await expect(lines.first()).toContainText('Looking at the board of shop · 3 times');
  await expect(lines.last()).toContainText('the status of shop');
  await expect(list(page)).toContainText('Only activity through this program since it started');
});

test('shows any name as plain text, and what has no name', async ({ page, world }) => {
  const repo = await begin(page, world);
  const names = [
    undefined,
    { name: 'bad\n\u202e\u001b[31mname <b>x</b>' },
    { name: 'x', title: 'Very long name '.repeat(40) },
    { name: 7, title: ['no text'] },
  ];
  for (const name of names) {
    const agent = connect(page, world, repo.path);
    await agent.introduce(name);
    expect((await agent.use('board')).failed).toBe(false);
  }
  // Agents of the newest revision do not introduce themselves, but say it each time.
  const _meta = { 'io.modelcontextprotocol/clientInfo': { name: 'codex-mcp-client', version: '1' } };
  await connect(page, world, repo.path).use('board', { _meta });
  await expect(notice(page)).toContainText('Codex and 4 more', { timeout: 10_000 });
  await notice(page).click();
  const shown = activities(page).locator('summary strong');
  await expect(shown).toHaveText(['Codex', 'Unknown program', 'Very long name Very long name Very long…', 'bad [31mname <b>x</b>', 'Unknown program']);
  await onPhone(page, { width: 320, height: 860 }, () => check(page, 'visits-names-320'));
});

test('a pause counts at once and after a restart', async ({ page, world }) => {
  const repo = await begin(page, world);
  const agent = await claude(page, world, repo);
  await agent.use('board');
  await notice(page).click({ timeout: 10_000 });
  await pause(page).click();
  await expect(pause(page)).toBeChecked();
  const refused = { text: 'The user has paused the tools for agents in OwO! Git Agent', failed: true };
  expect(await agent.use('board')).toEqual(refused);
  const lines = await reveal(page);
  await expect(lines.first()).toContainText('Refused', { timeout: 10_000 });
  await expect(lines.first()).toContainText('You have paused outside agents');
  // Another window, which saves all settings at once, does not let them in again.
  await call(page, 'PUT', '/settings', await call(page, 'GET', '/settings'));

  await page.goto(await world.startAgain());
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  const later = await claude(page, world, repo);
  expect(await later.use('board')).toEqual(refused);
  await services(page);
  await expect(pause(page)).toBeChecked();
  await pause(page).click();
  await expect(pause(page)).not.toBeChecked();
  expect((await later.use('board')).failed).toBe(false);
});

test('says why an agent got nothing', async ({ page, world }) => {
  const repo = await begin(page, world, 'local_only');
  expect((await (await claude(page, world, repo)).use('board')).failed).toBe(true);
  expect((await (await claude(page, world, new Repo(world.folder))).use('board')).failed).toBe(true);
  await notice(page).click({ timeout: 10_000 });
  const lines = await reveal(page);
  await expect(lines.first()).toContainText('Was not shown the board: its folder is not among your projects');
  await expect(lines.last()).toContainText('Was not shown the board of shop · This project allows only local models.');
  await expect(lines.getByText('Refused')).toHaveCount(2);
  await lines.last().getByRole('button', { name: 'Manage project permissions' }).click();
  await expect(list(page)).toHaveCount(0);
  const permissions = page.getByRole('tabpanel', { name: 'Permissions' });
  await expect(permissions.getByRole('combobox', { name: /Cloud models.*shop/ })).toHaveValue('local_only');
});

test('says where an agent was, and puts that folder on the list', async ({ page, world }, info) => {
  await begin(page, world);
  const other = world.repo('elsewhere/till');
  other.write('src/till.ts', 'export {};\n');
  other.commit('feat: till');
  const [above, inner] = [join(world.projects, 'elsewhere'), join(other.path, 'src')];
  mkdirSync(inner, { recursive: true });
  for (const folder of [above, inner]) {
    expect((await (await claude(page, world, new Repo(folder))).use('board')).failed).toBe(true);
  }
  await notice(page).click({ timeout: 10_000 });
  const lines = await reveal(page);
  const [till, whole] = [lines.filter({ hasText: inner }), lines.filter({ hasText: 'This folder is no Git project' })];
  // A folder that only contains projects cannot be one.
  await expect(whole).toContainText(above);
  await expect(whole.getByRole('button')).toHaveCount(0);
  await expect(till).toContainText('To allow it, add this project to the list');
  await check(page, `visits-elsewhere-${info.project.name}`);

  await till.getByRole('button', { name: `Add ${inner} to the projects` }).click();
  await expect(till).toContainText('This folder belongs to a project on the list by now');
  await expect(till.getByRole('button')).toHaveCount(0);
  expect((await call(page, 'GET', '/projects')).projects.map((project: { name: string }) => project.name)).toEqual(['shop', 'till']);

  // What is left of the subscriptions belongs to no project, so any folder will do.
  expect((await (await claude(page, world, new Repo(above))).use('quotas')).failed).toBe(false);
  const quotas = lines.filter({ hasText: 'Looking at the subscription quotas' });
  await expect(quotas).toHaveCount(1, { timeout: 10_000 });
  await expect(quotas).not.toContainText(above);
});

test('the notice can be switched off, and goes by itself', async ({ page, world }) => {
  const repo = await begin(page, world);
  const agent = await claude(page, world, repo);
  await agent.use('board');
  await expect(notice(page)).toBeVisible({ timeout: 10_000 });
  await services(page);
  await page.getByRole('switch', { name: 'Say when an agent is here' }).click();
  await expect(notice(page)).toHaveCount(0);
  await page.getByRole('button', { name: 'Show the list' }).click();
  await expect(list(page).getByRole('listitem')).toHaveCount(1);
  await page.keyboard.press('Escape');
  await page.getByRole('switch', { name: 'Say when an agent is here' }).click();
  await expect(notice(page)).toHaveCount(1);
  // As the service answers a minute later.
  await page.route('**/api/v1/agents/visits', async (route) => {
    const answer = await (await route.fetch()).json();
    const visits = answer.visits.map((visit: object) => ({ ...visit, now: false }));
    await route.fulfill({ json: { ...answer, visits } });
  });
  await expect(notice(page)).toHaveCount(0, { timeout: 10_000 });
});

test('three visitors and projects fit without scrolling and only the steps scroll past the heading', async ({ page, world, ui }) => {
  await begin(page, world);
  const last = new Date().toISOString();
  const names = ['Codex', 'Claude Code', 'Antigravity'];
  const visits = Array.from({ length: 24 }, (_, id) => ({
    id, connection: String(id), name: names[id < 22 ? 0 : id - 21], now: id === 21,
    tool: id % 2 ? 'board' : 'project_status', project: 'shop', elsewhere: null,
    refused: null, operation: null, ended: null, why: null, failed: 0, count: 1, first: last, last,
  })).reverse();
  await page.route('**/api/v1/agents/visits', (route) =>
    route.fulfill({ json: { shown: true, paused: false, stopped: [], visits } }));
  await page.route('**/api/v1/agents/hooks', (route) =>
    route.fulfill({ json: {
      agents: [{ agent: 'claude', state: 'on' }, { agent: 'codex', state: 'on' }],
      projects: ['shop', 'bakery', 'cafe'].map((name) => ({ id: name, name })), held: [], holds: [],
    } }));
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect(notice(page)).toContainText('Codex', { timeout: 10_000 });
  await notice(page).click();
  await page.setViewportSize({ width: 860, height: 720 });
  const first = activities(page).first();
  await expect(activities(page)).toHaveCount(3);
  await expect(first.locator('summary')).toContainText('Codex');
  await expect(first.locator('summary')).toContainText('22 uses today');
  await expect(list(page).locator('summary').filter({ hasText: 'Following 3 projects' })).toContainText('shop · bakery · cafe');
  const scroll = list(page).locator('.visits__scroll');
  await check(page, `${ui}-visits-compact`);
  expect(await scroll.evaluate((box) => box.scrollHeight - box.clientHeight)).toBeLessThanOrEqual(1);
  const lines = await reveal(page);
  await expect(lines).toHaveCount(10);
  const more = first.getByRole('button', { name: 'Show more' });
  await more.click();
  await expect(lines).toHaveCount(20);
  await more.click();
  await expect(lines).toHaveCount(22);
  await expect(more).toHaveCount(0);
  await settled(page);
  const recent = list(page).getByRole('button', { name: 'Recent activity', exact: true });
  const before = await recent.boundingBox();
  await scroll.evaluate((box) => { box.scrollTop = box.scrollHeight; });
  expect(await scroll.evaluate((box) => box.scrollTop)).toBeGreaterThan(0);
  expect(await recent.boundingBox()).toEqual(before);
  await expect(list(page).getByRole('button', { name: 'Close', exact: true })).toBeInViewport();
  await check(page, `${ui}-visits-scrolled`);
});

for (const scheme of ['light', 'dark'] as const) {
  test(`looks right at every width, ${scheme}`, async ({ page, world, ui }) => {
    await page.emulateMedia({ colorScheme: scheme });
    const repo = await begin(page, world);
    const agent = await claude(page, world, repo);
    await agent.use('project_status');
    await agent.use('board');
    await agent.use('line_history', { arguments: { path: 'a.txt' } });
    await agent.use('disk_usage');
    await agent.use('no_such_tool');
    await call(page, 'PUT', '/agents/visits', { paused: true });
    await agent.use('board');
    await call(page, 'PUT', '/agents/visits', { paused: false });
    await agent.use('board');
    for (const width of widths([1360, 860, 320])) {
      await page.setViewportSize({ width, height: 860 });
      const opener = page.getByRole('button', { name: /^Show projects · Claude Code: Looking at the board of shop$/ });
      await expect(notice(page).filter({ visible: true }).or(opener).first()).toBeVisible({ timeout: 10_000 });
      await check(page, `${ui}-visits-${scheme}-${width}`);
      if (await opener.isVisible()) {
        await opener.click();
        await expect(notice(page)).toBeInViewport();
        await check(page, `${ui}-visits-${scheme}-${width}-projects`);
      }
      await notice(page).click();
      await expect(await reveal(page)).toHaveCount(7);
      await check(page, `${ui}-visits-${scheme}-${width}-list`);
      await page.keyboard.press('Escape');
      await expect(list(page)).toHaveCount(0);
      if (width !== 1360) {
        // The list of projects lies on top of the page there.
        await page.keyboard.press('Escape');
        continue;
      }
      await services(page);
      await pause(page).scrollIntoViewIfNeeded();
      await check(page, `${ui}-visits-${scheme}-${width}-settings`);
      await page.keyboard.press('Escape');
    }
  });
}
