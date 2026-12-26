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

async function start(page: Page, world: World, agent_policy = 'allow') {
  const repo = world.repo('shop');
  repo.write('notes.txt', 'mine\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  const { projects } = await call(page, 'GET', '/projects');
  await call(page, 'PUT', `/projects/${projects[0].id}`, { ...projects[0], agent_policy });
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
  // German has the longest words, so it gets the narrowest page.
  for (const [language, view, another, width] of [
    ['de', 'Aufgaben', 'Neue Aufgabe', 320],
    ['zh-CN', '任务', '新任务', 360],
  ] as const) {
    await page.setViewportSize({ width, height: 800 });
    await speak(page, language);
    await openView(page, view);
    // Codex can say meanwhile that little is left. A message stays as long as the mouse is over it.
    await page.mouse.move(0, 0);
    await page.getByRole('button', { name: another }).first().click();
    await page.locator('.model-fields').scrollIntoViewIfNeeded();
    // The switches beside them must not leave a label one letter wide.
    if (ui === 'glass') {
      const labels = page.locator('.choice > strong').filter({ hasText: /^(Agent|Rechte|智能体|权限)$/ });
      await expect(labels).toHaveCount(2);
      for (const label of await labels.all()) expect((await label.boundingBox())!.height).toBeLessThan(30);
    }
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
  // Meanwhile, another window decides about the other agent. That stays.
  const now = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...now, agent_models: { claude: null, codex: { model: 'gpt-5.5-mini', effort: null } } });
  // A name that nobody has typed is not a wish for the usual model.
  await dialog.getByLabel(/^Model/).selectOption('Type a name …');
  await expect(dialog.getByRole('button', { name: 'Save' })).toBeDisabled();
  await expect(dialog.getByText('Type the name of the model first')).toBeVisible();
  await dialog.getByLabel(/^Model/).selectOption('opus');
  await dialog.getByLabel(/^How hard it thinks/).selectOption('xhigh');
  await check(page, `${ui}-models-settings`);
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect.poll(async () => (await call(page, 'GET', '/settings')).agent_models).toEqual({
    claude: { model: 'opus', effort: 'xhigh' },
    codex: { model: 'gpt-5.5-mini', effort: null },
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
  await write(page, 'make it');
  await expect(page.getByRole('button', { name: 'Start', exact: true })).toBeDisabled();
  await expect(page.getByText('Type the name of the model first')).toBeVisible();
  await page.getByLabel('Name of the model').fill('no-such-model');
  await begin(page);
  await expect(page.getByText('The chosen model does not work')).toBeVisible();
  await check(page, `${ui}-models-refused`);
  await page.getByText('Go on with another model').click();
  await model(page).selectOption('gpt-5.5');
  await page.getByRole('textbox', { name: 'What should be different?' }).fill('make it');
  await page.getByRole('button', { name: 'Send' }).click();
  await expect(page.getByText('Model: gpt-5.5 · Level: medium', { exact: true })).toBeVisible();
});

test('goes back to what the agent takes by itself, and asks for the list only then', async ({ page, world, ui }) => {
  await start(page, world);
  await model(page).selectOption('gpt-5.5-mini');
  await effort(page).selectOption('high');
  await write(page, 'make it');
  await begin(page);
  await expect(page.getByText('Model: gpt-5.5-mini · Level: high')).toBeVisible();
  // Whoever only looks at a task starts no agent.
  const asked: string[] = [];
  page.on('request', (request) => {
    if (/\/agents\/\w+\/models/.test(request.url())) asked.push(request.url());
  });
  await page.reload();
  await openView(page, 'Tasks');
  const change = page.getByText('Go on with another model');
  await expect(change).toBeVisible();
  await expect(page.getByText('Model: gpt-5.5-mini · Level: high')).toBeVisible();
  expect(asked).toEqual([]);
  await change.click();
  await expect(shown(page)).toHaveText('As before: gpt-5.5-mini · high');
  await expect.poll(() => asked.length).toBe(1);
  await model(page).selectOption('What Codex takes by itself: gpt-5.5 · medium');
  await check(page, `${ui}-models-goes-on`);
  await page.getByRole('textbox', { name: 'What should be different?' }).fill('again');
  await page.getByRole('button', { name: 'Send' }).click();
  await expect(page.getByText('Model: gpt-5.5 · Level: medium', { exact: true })).toBeVisible();
});

test('does not begin with another model than the one on screen', async ({ page, world }) => {
  await start(page, world);
  await expect(shown(page)).toHaveText('What Codex takes by itself: gpt-5.5 · medium');
  // Another window sets one for all projects.
  const now = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...now, agent_models: { claude: null, codex: { model: 'gpt-5.5-mini', effort: 'high' } } });
  await write(page, 'make it');
  await begin(page);
  await expect(page.getByText('The usual model was changed in another window')).toBeVisible();
  await expect(shown(page)).toHaveText('As in the settings: gpt-5.5-mini · high');
  await expect(page.getByRole('textbox', { name: 'What should be done?' })).toHaveValue('make it');
  await begin(page);
  await expect(page.getByText('Model: gpt-5.5-mini · Level: high')).toBeVisible();
});

test('starts no agent for a list in a project that has not allowed it', async ({ page, world }) => {
  const asked: string[] = [];
  page.on('request', (request) => {
    if (/\/agents\/\w+\/models/.test(request.url())) asked.push(request.url());
  });
  await start(page, world, 'ask');
  await expect(page.getByText('As soon as Codex may work in this project')).toBeVisible();
  await expect(shown(page)).toHaveText('What Codex takes by itself');
  expect(asked).toEqual([]);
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

test('says why Claude Code shows no limits when only the desktop app is signed in', async ({ page, world, ui }) => {
  await start(page, world);
  await page.route(/\/api\/v1\/plans(\?|$)/, async (route) => {
    const response = await route.fetch();
    const plans = await response.json();
    for (const plan of plans) {
      if (plan.agent === 'claude') Object.assign(plan, { signed_in: false, subscription: false, kind: null, windows: [], credits: null, checked_at: 1, error: null });
    }
    await route.fulfill({ response, json: plans });
  });
  await page.reload();
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByRole('tab', { name: 'AI services' }).click();
  const row = page.getByRole('list', { name: 'Subscriptions' }).getByRole('listitem').filter({ hasText: 'Claude Code' });
  await expect(row).toContainText('signing in to the desktop app does not count for it');
  await check(page, `${ui}-plan-signed-out`);
  await row.getByRole('button', { name: 'Set up' }).click();
  await expect(page.getByRole('dialog').last()).toContainText('claude auth login');
});
