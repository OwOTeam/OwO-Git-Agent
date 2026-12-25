import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { call, expect, open, openView, speak, test as base, type World } from './world';

const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');

const test = base.extend({
  world: async ({ world }, use) => {
    world.env.OWO_GIT_AGENT_CLAUDE = join(AGENTS, 'claude');
    world.env.OWO_GIT_AGENT_CODEX = join(AGENTS, 'codex');
    await use(world);
  },
});

async function start(page: Page, world: World) {
  const repo = world.repo('shop');
  repo.write('notes.txt', 'mine\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  const { projects } = await call(page, 'GET', '/projects');
  await call(page, 'PUT', `/projects/${projects[0].id}`, { ...projects[0], agent_policy: 'allow' });
  await page.reload();
  await openView(page, 'Tasks');
}

const model = (page: Page) => page.getByLabel(/^Model/);
const effort = (page: Page) => page.getByLabel(/^How hard it thinks/);
/** What the closed list shows. */
const shown = (page: Page) => model(page).locator('option:checked');
const write = (page: Page, text: string) => page.getByRole('textbox', { name: 'What should be done?' }).fill(text);
const begin = (page: Page) => page.getByRole('button', { name: 'Start', exact: true }).click();

test('a task gets the chosen model, and the project can keep it', async ({ page, world, ui }) => {
  await start(page, world);
  await expect(shown(page)).toHaveText('What Codex takes by itself: gpt-5.5 · medium');
  await expect(page.getByText('Nothing is set here, so Codex decides')).toBeVisible();
  await expect(effort(page).locator('option:checked')).toHaveText('Usual for the model: medium');
  await model(page).selectOption('gpt-5.5-mini');
  await effort(page).selectOption('high');
  await expect(page.getByText('Only for this task')).toBeVisible();
  await check(page, `${ui}-models-form`);
  await write(page, 'make it');
  await begin(page);
  await expect(page.getByText('Model: gpt-5.5-mini · Level: high')).toBeVisible();

  // It counted once.
  await page.getByRole('button', { name: 'New task' }).click();
  await expect(shown(page)).toHaveText('What Codex takes by itself: gpt-5.5 · medium');
  await model(page).selectOption('gpt-5.5-mini');
  await page.getByRole('button', { name: 'Always use this in this project' }).click();
  await expect(shown(page)).toHaveText('As in this project: gpt-5.5-mini');
  await expect(page.getByText('Set for this project')).toBeVisible();
  // The other agent has models of its own, and names behind short names.
  await page.getByRole('group', { name: 'Agent' }).getByRole('button', { name: 'Claude Code' }).click();
  await model(page).selectOption('haiku');
  await expect(page.getByText('At the moment this is claude-haiku-5-5')).toBeVisible();
  await page.getByRole('group', { name: 'Agent' }).getByRole('button', { name: 'Codex' }).click();
  await page.getByRole('button', { name: 'Follow the settings again' }).click();
  await expect(shown(page)).toHaveText('What Codex takes by itself: gpt-5.5 · medium');
  await page.setViewportSize({ width: 360, height: 800 });
  for (const [language, view, another] of [
    ['de', 'Aufgaben', 'Neue Aufgabe'],
    ['zh-CN', '任务', '新任务'],
  ] as const) {
    await speak(page, language);
    await openView(page, view);
    await page.getByRole('button', { name: another }).first().click();
    await page.locator('.model-fields').scrollIntoViewIfNeeded();
    await check(page, `${ui}-models-form-${language}`);
  }
});

test('the settings have a model for each agent', async ({ page, world, ui }) => {
  await start(page, world);
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByRole('tab', { name: 'AI services' }).click();
  const agent = page.getByRole('list', { name: 'Subscriptions' }).getByRole('listitem').filter({ hasText: 'Claude Code' });
  await agent.getByRole('button', { name: 'Set up' }).click();
  const dialog = page.getByRole('dialog').last();
  await dialog.getByLabel(/^Model/).selectOption('opus');
  await dialog.getByLabel(/^How hard it thinks/).selectOption('xhigh');
  await check(page, `${ui}-models-settings`);
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect.poll(async () => (await call(page, 'GET', '/settings')).agent_models).toEqual({
    claude: { model: 'opus', effort: 'xhigh' },
    codex: null,
  });
  await page.reload();
  await openView(page, 'Tasks');
  await page.getByRole('group', { name: 'Agent' }).getByRole('button', { name: 'Claude Code' }).click();
  await expect(shown(page)).toHaveText('As in the settings: opus · xhigh');
  await expect(page.getByText('From the settings, for all projects')).toBeVisible();
});

test('says that the model does not work, and goes on with another one', async ({ page, world, ui }) => {
  await start(page, world);
  await model(page).selectOption('Type a name …');
  await page.getByLabel('Name of the model').fill('no-such-model');
  await write(page, 'make it');
  await begin(page);
  await expect(page.getByText('The chosen model does not work')).toBeVisible();
  await check(page, `${ui}-models-refused`);
  await page.getByText('Go on with another model').click();
  await model(page).selectOption('gpt-5.5');
  await page.getByRole('textbox', { name: 'What should be different?' }).fill('make it');
  await page.getByRole('button', { name: 'Send' }).click();
  await expect(page.getByText('Model: gpt-5.5', { exact: true })).toBeVisible();
});

test('shows the plan and the credits beside it', async ({ page, world, ui }) => {
  // The agents are started in the folder of the program.
  const data = join(world.folder, 'home');
  writeFileSync(join(data, 'credits-codex'), '85');
  writeFileSync(join(data, 'credits-claude'), '');
  await start(page, world);
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByRole('tab', { name: 'AI services' }).click();
  const list = page.getByRole('list', { name: 'Subscriptions' });
  const claude = list.getByRole('listitem').filter({ hasText: 'Claude Code' });
  await expect(claude).toContainText('Max');
  await expect(claude).toContainText('$12.40 of $50.00 spent in this period');
  await expect(list.getByRole('listitem').filter({ hasText: 'Codex' })).toContainText('Credits beside it: 1,240 left');
  await expect(page.locator('.toast, .notice').filter({ hasText: 'only 15% left' })).toContainText('Once it is used up, credits pay');
  await page.getByRole('tab', { name: 'Usage' }).click();
  const limits = page.getByRole('list', { name: 'Subscriptions' });
  await expect(limits.getByRole('listitem')).toHaveCount(5);
  await expect(limits.getByText('Credits beside it: 1,240 left')).toBeVisible();
  await check(page, `${ui}-models-credits`);
});
