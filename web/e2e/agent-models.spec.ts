import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { call, expect, open, openView, speak, test as base, type World } from './world';
import { panel, pickModel, shut } from './taskBox';

const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');

const test = base.extend({
  world: async ({ world }, use) => {
    world.env.OWO_GIT_AGENT_CLAUDE = join(AGENTS, 'claude');
    world.env.OWO_GIT_AGENT_CODEX = join(AGENTS, 'codex');
    await use(world);
  },
});

async function start(page: Page, world: World, agent_policy = 'allow', ai_policy?: string) {
  const repo = world.repo('shop');
  repo.write('notes.txt', 'mine\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  const { projects } = await call(page, 'GET', '/projects');
  await call(page, 'PUT', `/projects/${projects[0].id}`, { ...projects[0], agent_policy, ...(ai_policy && { ai_policy }) });
  await page.reload();
  await openView(page, 'Tasks');
}

/** What the button for the model says. */
const shown = (page: Page) => page.getByRole('button', { name: /^(Who does it|Model): / });
/** The entry of the open panel that counts. */
const counts = (page: Page) => page.getByRole('dialog').getByRole('group', { name: /^Models of/ }).locator('[aria-pressed=true]');
const level = async (page: Page, name: string) => {
  await page.getByRole('group', { name: 'How hard it thinks' }).getByRole('button', { name, exact: true }).click();
};
const write = (page: Page, text: string) => page.getByRole('textbox', { name: 'What should be done?' }).fill(text);
const begin = (page: Page) => page.getByRole('button', { name: 'Start task', exact: true }).click();

test('a task gets the chosen model, and the project can keep it', async ({ page, world, ui }) => {
  await start(page, world);
  await expect(shown(page)).toHaveAccessibleName('Who does it: Codex · GPT-5.5 · medium');
  const who = await panel(page, 'Who does it');
  await expect(counts(page)).toHaveText('Default: GPT-5.5 · medium');
  await expect(who.getByRole('group', { name: 'How hard it thinks' }).locator('[aria-pressed=true]')).toHaveText('Default: medium');
  await who.getByRole('button', { name: 'GPT-5.5-MINI', exact: true }).click();
  await level(page, 'high');
  await expect(page.getByText('Only for this task')).toBeVisible();
  await check(page, `${ui}-models-form`);
  // Only what was looked for is left, from both agents.
  await who.getByLabel('Search models').fill('mini');
  await expect(who.getByRole('group', { name: /^Models of/ })).toHaveCount(1);
  await shut(page, who);
  await expect(shown(page)).toHaveAccessibleName('Who does it: Codex · GPT-5.5-MINI · high');
  await write(page, 'make it');
  await begin(page);
  await expect(page.getByText('Model: gpt-5.5-mini · Level: high')).toBeVisible();

  // It counted once.
  await page.getByRole('button', { name: 'New task' }).click();
  await expect(shown(page)).toHaveAccessibleName('Who does it: Codex · GPT-5.5 · medium');
  await panel(page, 'Who does it');
  await page.getByRole('button', { name: 'GPT-5.5-MINI', exact: true }).click();
  await page.getByRole('button', { name: 'Always use this in this project' }).click();
  await expect(counts(page)).toHaveText('As in this project: GPT-5.5-MINI');
  // The other agent has models of its own, and names behind short names.
  await page.getByRole('group', { name: 'Models of Claude Code' }).getByRole('button', { name: 'Haiku', exact: true }).click();
  await expect(page.getByText('At the moment this is claude-haiku-5-5')).toBeVisible();
  await page.getByRole('group', { name: 'Models of Codex' }).getByRole('button', { name: /^As in this project/ }).click();
  await page.getByRole('button', { name: 'Follow the settings again' }).click();
  await expect(counts(page)).toHaveText('Default: GPT-5.5 · medium');
  await page.keyboard.press('Escape');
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
    await page.locator('.task-box__end .chip').click();
    await check(page, `${ui}-models-form-${language}`);
    await page.keyboard.press('Escape');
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
  await pickModel(page, 'Claude Code');
  await expect(shown(page)).toHaveAccessibleName('Who does it: Claude Code · Opus · xhigh');
});

test('says that the model does not work, and goes on with another one', async ({ page, world, ui }) => {
  await start(page, world);
  await write(page, 'make it');
  const who = await panel(page, 'Who does it');
  await who.getByRole('group', { name: 'Models of Codex' }).getByRole('button', { name: 'Type a name …' }).click();
  await expect(page.getByRole('button', { name: 'Start task', exact: true })).toBeDisabled();
  await expect(page.getByText('Type the name of the model first')).toBeVisible();
  await page.getByLabel('Name of the model').fill('no-such-model');
  await shut(page, who);
  await begin(page);
  await expect(page.getByText('The chosen model does not work')).toBeVisible();
  await check(page, `${ui}-models-refused`);
  const again = await panel(page, 'Model');
  await again.getByRole('button', { name: 'GPT-5.5', exact: true }).click();
  await shut(page, again);
  await page.getByRole('textbox', { name: 'What should be different?' }).fill('make it');
  await page.getByRole('button', { name: 'Send' }).click();
  await expect(page.getByText('Model: gpt-5.5 · Level: medium', { exact: true })).toBeVisible();
});

test('goes back to what the agent takes by itself, and asks for the list only then', async ({ page, world, ui }) => {
  await start(page, world);
  const who = await panel(page, 'Who does it');
  await who.getByRole('button', { name: 'GPT-5.5-MINI', exact: true }).click();
  await level(page, 'high');
  await shut(page, who);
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
  await expect(shown(page)).toHaveAccessibleName('Model: Codex · gpt-5.5-mini · high');
  await expect(page.getByText('Model: gpt-5.5-mini · Level: high')).toBeVisible();
  expect(asked).toEqual([]);
  const other = await panel(page, 'Model');
  await expect(counts(page)).toHaveText('As before: GPT-5.5-MINI · high');
  await expect.poll(() => asked.length).toBe(1);
  await other.getByRole('button', { name: 'Default: GPT-5.5 · medium' }).click();
  await check(page, `${ui}-models-goes-on`);
  await shut(page, other);
  await expect(page.getByText('It has to read the conversation so far again')).toBeVisible();
  await page.getByRole('textbox', { name: 'What should be different?' }).fill('again');
  await page.getByRole('button', { name: 'Send' }).click();
  await expect(page.getByText('Model: gpt-5.5 · Level: medium', { exact: true })).toBeVisible();
});

test('does not begin with another model than the one on screen', async ({ page, world }) => {
  await start(page, world);
  await expect(shown(page)).toHaveAccessibleName('Who does it: Codex · GPT-5.5 · medium');
  // Another window sets one for all projects.
  const now = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...now, agent_models: { claude: null, codex: { model: 'gpt-5.5-mini', effort: 'high' } } });
  await write(page, 'make it');
  await begin(page);
  await expect(page.getByText('The usual model was changed in another window')).toBeVisible();
  await expect(shown(page)).toHaveAccessibleName('Who does it: Codex · GPT-5.5-MINI · high');
  await expect(page.getByRole('textbox', { name: 'What should be done?' })).toHaveValue('make it');
  await begin(page);
  await expect(page.getByText('Model: gpt-5.5-mini · Level: high')).toBeVisible();
});

test('lists the models before a project has allowed agents, without starting one in it', async ({ page, world, ui }) => {
  const asked: string[] = [];
  page.on('request', (request) => {
    if (/\/agents\/\w+\/models/.test(request.url())) asked.push(new URL(request.url()).searchParams.get('project') ?? '');
  });
  await start(page, world, 'ask');
  // The project could have a default of its own, which nobody has read.
  const who = await panel(page, 'Who does it');
  await expect(counts(page)).toHaveText('Default (usually GPT-5.5 · medium)');
  await expect(who.getByRole('group', { name: 'Models of Codex' }).getByRole('button')).toHaveText(['Default (usually GPT-5.5 · medium)', 'GPT-5.5', 'GPT-5.5-MINI', 'Type a name …']);
  expect(new Set(asked)).toEqual(new Set(['']));
  await check(page, `${ui}-models-before-consent`);
});

test('asks no agent for its models where only local models are allowed', async ({ page, world }) => {
  const asked: string[] = [];
  page.on('request', (request) => {
    if (/\/agents\/\w+\/models/.test(request.url())) asked.push(request.url());
  });
  await start(page, world, 'ask', 'local_only');
  await panel(page, 'Who does it');
  await expect(page.getByText('This project allows only local models, so Codex is not asked')).toBeVisible();
  await expect(counts(page)).toHaveText('Default (Codex decides)');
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
  // Shut and open, each account says what comes beside its limits.
  const folders = limits.locator('[aria-expanded]');
  await expect(folders.filter({ hasText: 'Codex' })).toContainText('Credits beside it: 1,240 left');
  for (const name of ['Codex', 'Claude Code']) await folders.filter({ hasText: name }).click();
  await expect(limits.getByRole('listitem').filter({ hasNot: page.locator('[aria-expanded]') })).toHaveCount(5);
  await expect(limits.getByText('Credits beside it: 1,240 left')).toBeVisible();
  await check(page, `${ui}-models-credits`);
});

test('says why Claude Code shows no limits when only the desktop app is signed in', async ({ page, world, ui }) => {
  await page.setViewportSize({ width: 860, height: 720 });
  await start(page, world);
  await page.route(/\/api\/v1\/plans(\?|$)/, async (route) => {
    const response = await route.fetch();
    const plans = await response.json();
    for (const plan of plans) {
      if (plan.agent === 'codex') Object.assign(plan, { installed: false });
      if (plan.agent === 'claude') Object.assign(plan, { signed_in: false, subscription: false, kind: null, windows: [], credits: null, checked_at: 1, error: null });
    }
    await route.fulfill({ response, json: plans });
  });
  await page.reload();
  await openView(page, 'Tasks');
  await write(page, 'check sign-in');
  const begin = page.getByRole('button', { name: 'Start task' });
  await expect(page.getByText('Not installed on this computer.')).toBeVisible();
  await expect(begin).toBeDisabled();
  const services = page.locator('.new-task').getByRole('button', { name: 'AI services' });
  const accounts = page.getByRole('list', { name: 'Subscriptions' }).getByRole('listitem');
  await services.click();
  const codex = accounts.filter({ has: page.getByText('Codex', { exact: true }) });
  await expect(codex).toBeFocused();
  await expect(codex).toBeInViewport({ ratio: 1 });
  await expect(codex).toHaveClass(/settings-target/);
  await expect(codex).toContainText('Codex is not installed on this computer.');
  await page.keyboard.press('Escape');
  await expect(accounts).toHaveCount(0);
  await pickModel(page, 'Claude Code');
  await expect(page.getByText('Signed out', { exact: true })).toBeVisible();
  await expect(begin).toBeDisabled();
  await services.click();
  const row = accounts.filter({ hasText: 'Claude Code' });
  await expect(row).toBeFocused();
  await expect(row).toBeInViewport({ ratio: 1 });
  await expect(row).toContainText('signing in to the desktop app does not count for it');
  await check(page, `${ui}-plan-signed-out`);
  await row.getByRole('button', { name: 'Set up' }).click();
  await expect(page.getByRole('dialog').last()).toContainText('claude auth login');
});
