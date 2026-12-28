import type { Page } from '@playwright/test';
import type { TaskModels, TaskSource, TaskSummary } from '../src/api/types';
import { check } from './checks';
import { panel, shut } from './taskBox';
import { CLOUD, KEY, MODEL, taskAgents, taskProvider } from './taskModelProvider';
import { dismissQuota } from './workshop';
import { agree, call, expect, open, openView, speak, test as base, type World } from './world';

const GATEWAY = 'Cloud test gateway';
const startButton = (page: Page) => page.getByRole('button', { name: 'Start task', exact: true });
const description = (page: Page) => page.getByRole('textbox', { name: 'What should be done?' });
const providerGroup = (page: Page, name: string) => page.getByRole('group', { name: `Models of ${name}`, exact: true });

const test = base.extend<{ provider: Awaited<ReturnType<typeof taskProvider>> }>({
  provider: async ({}, use) => {
    const provider = await taskProvider();
    try {
      await use(provider);
    } finally {
      provider.close();
    }
  },
});

async function prepare(page: Page, world: World, url: string, policy = 'allow') {
  taskAgents(world);
  const repo = world.repo('shop');
  repo.write('README.md', 'Shop\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  const { projects: [project] } = await call(page, 'GET', '/projects');
  const path = `/projects/${project.id}`;
  await call(page, 'PUT', path, { ...project, ai_policy: policy, agent_policy: 'allow' });
  await call(page, 'PUT', '/providers/ollama', { base_url: url, model: MODEL, key: KEY });
  await call(page, 'PUT', '/providers/custom', { base_url: url, model: CLOUD, name: GATEWAY, key: KEY });
  await page.reload();
  await openView(page, 'Tasks');
  return { repo, path };
}

async function pick(page: Page, source: string, model: string) {
  const who = await panel(page, 'Who does it');
  await who.getByRole('button', { name: source, exact: true }).click();
  await providerGroup(page, source).getByRole('button', { name: model, exact: true }).click();
  await shut(page, who);
}

async function testModel(page: Page, paid = false) {
  await startButton(page).click();
  const question = page.getByRole('dialog').last();
  await expect(question).toContainText('8192-token');
  if (paid) await expect(question).toContainText('may incur a small charge');
  const trial = page.waitForRequest((request) => request.url().endsWith('/agents/tries'));
  await agree(page, 'Test tool use');
  expect((await trial).postDataJSON().seen_route).toBeTruthy();
}

async function dispatch(page: Page) {
  await startButton(page).click();
  const create = page.waitForRequest((req) => req.method() === 'POST' && req.url().endsWith('/tasks'));
  await agree(page, 'Confirm model');
  expect((await create).postDataJSON().seen_route).toBeTruthy();
}

for (const payer of ['local', 'metered', 'unknown'] as const) {
  test(`a ${payer} model can test, work and be accepted from a board card`, async ({ page, world, provider, ui }) => {
    provider.showTags = payer !== 'unknown';
    const { repo, path } = await prepare(page, world, provider.url, payer === 'local' ? 'local_only' : 'allow');
    const source = payer === 'local' ? 'Ollama' : GATEWAY;
    const model = payer === 'metered' ? CLOUD : MODEL;
    const label = `${model} · ${source}`;
    const cost = payer === 'local' ? 'Free to use' : 'Cost unknown';
    // The metered alias is served on loopback as well.
    await openView(page, 'Board');
    const idea = page.getByRole('textbox', { name: 'Note an idea' });
    await idea.fill('Update the shop');
    await idea.press('Enter');
    const card = page.getByRole('listitem').filter({ has: page.getByRole('button', { name: /^Update the shop/ }) });
    await card.getByRole('button', { name: /^Update the shop/ }).click({ button: 'right' });
    await page.getByRole('menuitem', { name: 'Give to an agent' }).click();
    await expect(description(page)).toHaveValue('Update the shop');
    await pick(page, source, model);
    await testModel(page, payer !== 'local');
    await expect(page.getByText('The model can use tools, so you can send the task now.')).toBeVisible();
    expect(provider.probes).toBe(2);
    expect(provider.turns).toBe(0);
    await dispatch(page);
    const head = page.locator('.task__head');
    await expect(head).toContainText(label);
    await expect(head).toContainText(cost);
    await expect(head).toContainText('Ready to review');
    await expect(head).not.toContainText('Codex');
    await expect(page.getByRole('region', { name: 'Changes in answer.txt' })).toContainText('ok');
    const status = page.locator('.task-say .task-route-status');
    await expect(status).toContainText(payer === 'metered' ? 'Usage-based billing' : cost);
    await expect(status).not.toContainText('The model can use tools');
    await expect(status).not.toContainText('8192');
    await check(page, `${ui}-task-model-${payer}`);
    await head.getByRole('button', { name: 'Accept result' }).click();
    await expect(head).toContainText('Accepted');
    expect(repo.read('answer.txt')).toBe('ok');
    const tasks = await call(page, 'GET', `${path}/tasks`) as TaskSummary[];
    expect(tasks[0]).toMatchObject({ route: { model, provider: payer === 'local' ? 'ollama' : 'custom' }, payer });

    await openView(page, 'Board');
    expect(tasks[0]?.bill?.cost).toBe(payer === 'local' ? 0 : null);
    await expect(card).toContainText(label);
    await expect(card).toContainText(cost);
    await page.getByRole('button', { name: 'Desks', exact: true }).click();
    await expect(page.locator('.desks')).toContainText(label);
    await expect(page.locator('.desks')).toContainText(cost);

    await openView(page, 'Tasks');
    await page.getByRole('button', { name: 'New task' }).click();
    await expect(page.getByRole('button', { name: `Who does it: ${label}` })).toBeVisible();
    expect(provider.probes).toBe(2);
  });
}

test('sources, models and permissions explain why they cannot be used', async ({ page, world, provider }) => {
  await prepare(page, world, provider.url, 'local_only');
  await call(page, 'PUT', '/providers/openai', { base_url: provider.url, model: MODEL, key: KEY });
  await call(page, 'DELETE', '/providers/openai/keys/main');
  const who = await panel(page, 'Who does it');
  await who.getByRole('button', { name: 'OpenAI API', exact: true }).click();
  await expect(providerGroup(page, 'OpenAI API')).toContainText('The API key is missing');
  await expect(providerGroup(page, 'OpenAI API').getByRole('button').first()).toBeDisabled();
  await who.getByRole('button', { name: GATEWAY, exact: true }).click();
  await expect(providerGroup(page, GATEWAY)).toContainText('This project allows only local models');
  await expect(providerGroup(page, GATEWAY).getByRole('button', { name: CLOUD, exact: true })).toBeDisabled();
  await who.getByRole('button', { name: 'Ollama', exact: true }).click();
  await providerGroup(page, 'Ollama').getByRole('button', { name: MODEL, exact: true }).click();
  await shut(page, who);
  const levels = await panel(page, 'Permissions');
  const automatic = levels.getByRole('button', { name: 'Automatic' });
  await expect(automatic).toHaveAccessibleDescription('Edit in the task folder without asking and ask about other actions.');
  const full = levels.getByRole('button', { name: 'Everything' });
  await expect(full).toBeDisabled();
  await expect(full).toHaveAccessibleDescription('Full access is unavailable in local-only projects');
});

for (const [result, words] of [
  ['no', 'The model could not use tools. Try again or choose another model.'],
  ['unavailable', 'Check the connection and try again when the provider responds.'],
  ['refused', 'The model could not use tools. Try again or choose another model.'],
] as const) {
  test(`the ${result} tool test result leaves the task unsent`, async ({ page, world, provider }) => {
    const { path } = await prepare(page, world, provider.url);
    provider.outcome = result;
    await description(page).fill('Update the shop');
    await pick(page, 'Ollama', MODEL);
    await testModel(page);
    await expect(page.locator('.task-route-status')).toContainText(words);
    if (result === 'unavailable') {
      await expect(startButton(page)).toBeEnabled();
      provider.outcome = 'yes';
      await testModel(page);
      await expect(page.locator('.task-route-status')).toContainText('The model can use tools');
    } else {
      await expect(startButton(page)).toBeDisabled();
      // It stays on offer: the same name can stand for a better version later.
      const who = await panel(page, 'Who does it');
      await expect(who.getByRole('button', { name: MODEL, exact: true }).first()).toBeEnabled();
      await shut(page, who);
      provider.outcome = 'yes';
      await page.locator('.task-route-status').getByRole('button', { name: 'Try again' }).click();
      await agree(page, 'Test tool use');
      await expect(page.locator('.task-route-status')).toContainText('The model can use tools');
      await expect(startButton(page)).toBeEnabled();
    }
    await expect(description(page)).toHaveValue('Update the shop');
    expect(await call(page, 'GET', `${path}/tasks`)).toEqual([]);
  });
}

test('the tool test can be stopped without sending the task', async ({ page, world, provider }) => {
  const { path } = await prepare(page, world, provider.url);
  provider.outcome = 'hold';
  await description(page).fill('Update the shop');
  await pick(page, GATEWAY, CLOUD);
  await testModel(page, true);
  await expect.poll(() => provider.probes).toBe(1);
  await expect(page.getByText('Testing tool use…')).toBeVisible();
  await page.getByRole('button', { name: 'Stop model test' }).click();
  await expect(page.locator('.task-route-status')).toContainText('Send the task again to restart the test.');
  await expect(startButton(page)).toBeEnabled();
  await expect.poll(() => provider.abandoned).toBe(1);
  expect(await call(page, 'GET', `${path}/tasks`)).toEqual([]);
});

test('a removed gateway still explains both the current task and the last choice', async ({ page, world, provider }) => {
  await prepare(page, world, provider.url);
  await description(page).fill('only talk');
  await pick(page, GATEWAY, CLOUD);
  await testModel(page, true);
  await expect(page.locator('.task-route-status')).toContainText('The model can use tools');
  await dispatch(page);
  const label = `${CLOUD} · ${GATEWAY}`;
  const change = page.getByRole('button', { name: `Change model: ${label}` });
  await expect(change).toBeVisible();
  await call(page, 'DELETE', '/providers/custom/keys/main');
  await call(page, 'PUT', '/providers/custom', { base_url: '', model: '' });
  await change.click();
  const group = providerGroup(page, GATEWAY);
  await expect(group).toContainText('No AI model is set up yet');
  await expect(group.getByRole('button', { name: CLOUD, pressed: true })).toBeDisabled();
  await shut(page, page.getByRole('dialog', { name: 'Change model', exact: true }));
  await page.getByRole('button', { name: 'New task' }).click();
  await expect(page.getByRole('button', { name: `Who does it: ${label}` })).toBeVisible();
  await expect(page.locator('.new-task .task-route-status')).toContainText('No AI model is set up yet');
});

test('a reply without action can be continued with another model', async ({ page, world, provider, ui }) => {
  const { repo, path } = await prepare(page, world, provider.url);
  await description(page).fill('only talk');
  await pick(page, 'Ollama', MODEL);
  await testModel(page);
  await expect(page.locator('.task-route-status')).toContainText('The model can use tools');
  await dispatch(page);
  const task = page.locator('.task');
  await expect(task.getByText('It replied without doing any work.', { exact: true })).toBeVisible();
  await expect(task.getByRole('button', { name: 'Accept result' })).toHaveCount(0);
  await expect(task.getByRole('button', { name: 'Say more' })).toBeVisible();
  await check(page, `${ui}-task-model-nothing-done`);
  await task.getByRole('button', { name: /^Change model:/ }).click();
  const change = page.getByRole('dialog', { name: 'Change model', exact: true });
  await change.getByRole('button', { name: GATEWAY, exact: true }).click();
  await providerGroup(page, GATEWAY).getByRole('button', { name: CLOUD, exact: true }).click();
  await shut(page, change);
  await task.getByRole('textbox', { name: 'Say more' }).fill('Please edit the file');
  await task.getByRole('button', { name: 'Say more' }).click();
  const trial = page.waitForRequest((request) => request.url().endsWith('/agents/tries'));
  await agree(page, 'Test tool use');
  expect((await trial).postDataJSON().seen_route).toBeTruthy();
  await expect(task.locator('.task-route-status')).toContainText('The model can use tools');
  await task.getByRole('button', { name: 'Say more' }).click();
  const changeRequest = page.waitForRequest((req) => req.method() === 'PUT' && req.url().endsWith('/model'));
  const resume = page.waitForRequest((req) => req.url().endsWith('/say'));
  await agree(page, 'Resume task');
  const receipt = (await changeRequest).postDataJSON().seen_route;
  expect(receipt).toBeTruthy();
  expect((await resume).postDataJSON().seen_route).toBe(receipt);
  await expect(task.getByRole('button', { name: 'Accept result' })).toBeVisible();
  const [saved] = await call(page, 'GET', `${path}/tasks`) as TaskSummary[];
  expect(saved).toMatchObject({ state: 'ready', route: { provider: 'custom', model: CLOUD } });
  expect(repo.read('answer.txt')).toBe('ok');
});

test('choosing a model from a provider keeps its expanded list and keyboard focus', async ({ page, world, provider }) => {
  await prepare(page, world, provider.url);
  const asked: string[] = [];
  page.on('request', (req) => { if (req.url().includes('/task-models?provider=')) asked.push(new URL(req.url()).search); });
  const who = await panel(page, 'Who does it');
  const codex = providerGroup(page, 'Codex');
  const selected = codex.getByRole('button', { pressed: true });
  await expect(selected).toBeVisible();
  await who.getByRole('button', { name: 'Ollama', exact: true }).click();
  const rows = providerGroup(page, 'Ollama').getByRole('button');
  await expect(rows).toHaveCount(2);
  const names = await rows.allTextContents();
  await rows.first().focus();
  await page.keyboard.press('Enter');
  await expect(rows.first()).toHaveAttribute('aria-pressed', 'true');
  await expect(rows.first()).toBeFocused();
  expect(await rows.allTextContents()).toEqual(names);
  await who.getByRole('button', { name: 'Codex', exact: true }).click();
  await expect(codex.getByRole('button', { pressed: false }).first()).toBeVisible();
  await expect(selected).toHaveCount(0);
  await who.getByRole('button', { name: 'Ollama', exact: true }).click();
  expect(await rows.allTextContents()).toEqual(names);
  expect(asked).toEqual(['?provider=ollama']);
  await shut(page, who);
  await expect(page.getByRole('button', { name: /^Who does it: fixture-model · Ollama/ })).toBeFocused();
});

for (const [language, width, scheme] of [
  ['de', 860, 'light'], ['de', 860, 'dark'], ['de', 1360, 'light'],
  ['en', 860, 'dark'], ['en', 1360, 'light'],
] as const) {
  test(`many sources at ${width}px in ${language} and ${scheme} mode`, async ({ page, world, provider, ui }) => {
    const labels = language === 'de'
      ? { tasks: 'Aufgaben', source: 'Wer es macht', search: 'Modelle suchen' }
      : { tasks: 'Tasks', source: 'Who does it', search: 'Search models' };
    await prepare(page, world, provider.url);
    const { projects: [project] } = await call(page, 'GET', '/projects');
    const path = `/projects/${project.id}/task-models`;
    const more = ['anthropic', 'openai', 'deepseek', 'lmstudio', 'gemini', 'openrouter', 'mistral', 'qwen', 'moonshot', 'zhipu', 'xai'];
    for (const id of more) {
      await call(page, 'PUT', `/providers/${id}`, { base_url: provider.url, model: id === 'anthropic' ? 'claude-sonnet-4-6' : MODEL, key: KEY });
    }
    const catalog = await call(page, 'GET', path) as TaskModels;
    expect(catalog.sources.map(({ id }) => id).sort()).toEqual([...more, 'ollama', 'custom'].sort());
    // Keep the 32 long-name fixtures in addition to the configured catalog.
    const sample = catalog.sources.find(({ id }) => id === 'ollama')!;
    const many: TaskSource[] = Array.from({ length: 32 }, (_, at) => ({
      ...sample, id: `source-${at + 1}`, name: `Model server ${at + 1} with a long name`,
    }));
    await page.route(`**${path}*`, (request) => request.fulfill({ json: { ...catalog, sources: [...catalog.sources, ...many] } }));
    await speak(page, language);
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width, height: width === 860 ? 720 : 860 });
    await openView(page, labels.tasks);
    const button = page.getByRole('button', { name: new RegExp(`^${labels.source}:`) });
    await button.focus();
    await page.keyboard.press('Enter');
    const who = page.getByRole('dialog', { name: labels.source, exact: true });
    const search = who.getByRole('searchbox', { name: labels.search });
    await expect(search).toBeFocused();
    const rail = who.locator('.model-panel__rail');
    await expect(rail.getByRole('button', { name: /^Model server/ })).toHaveCount(32);
    expect(await rail.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
    const longName = rail.getByRole('button', { name: 'Model server 32 with a long name', exact: true });
    await expect(longName.locator('.model-panel__source-name')).toHaveAttribute('title', 'Model server 32 with a long name');
    await expect(rail.getByRole('button', { name: GATEWAY, exact: true }).locator('small')).toHaveAttribute('title', / · /);
    await check(page, `${ui}-task-model-sources-${language}-${width}-${scheme}`);
    await search.fill('Model server 32 with a long name');
    await expect(rail.getByRole('button', { name: /^Model server/ })).toHaveCount(1);
    const filtered = rail.getByRole('button', { name: 'Model server 32 with a long name', exact: true });
    await page.keyboard.press('Enter');
    await expect(search).toBeFocused();
    for (let step = 0; step < 4; step++) await page.keyboard.press('Tab');
    await expect(filtered).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(filtered).toBeFocused();
    await expect(who.getByRole('button', { name: MODEL, exact: true })).toBeVisible();
    await shut(page, who);
    await expect(button).toBeFocused();
  });
}

test('only the two agents appear until a provider is added through settings', async ({ page, world, provider }) => {
  taskAgents(world);
  const repo = world.repo('shop');
  repo.write('README.md', 'Shop\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  await openView(page, 'Tasks');
  const who = await panel(page, 'Who does it');
  const groups = who.getByRole('group', { name: /^Models of / });
  const search = who.getByRole('searchbox', { name: 'Search models' });
  const add = who.getByRole('button', { name: 'Add a provider', exact: true });
  await expect(search).toBeFocused();
  await expect(groups).toHaveCount(2);
  for (const agent of ['Claude Code', 'Codex']) await expect(providerGroup(page, agent)).toBeVisible();
  await search.fill('no matching model');
  await expect(groups).toHaveCount(0);
  for (let step = 0; step < 20 && !await add.evaluate((el) => el === document.activeElement); step++) {
    await page.keyboard.press('Tab');
  }
  await expect(add).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(who).toHaveCount(0);
  const services = page.getByRole('tabpanel', { name: 'AI services' });
  await services.getByRole('button', { name: 'Add a provider' }).click();
  const form = page.getByRole('dialog', { name: 'Add a provider', exact: true });
  await form.getByLabel('Provider').selectOption('custom');
  await form.getByLabel(/^Name/).fill(GATEWAY);
  await form.getByLabel('Address').fill(provider.url);
  await form.getByRole('combobox', { name: 'Model' }).fill(MODEL);
  await form.getByRole('button', { name: 'Save and use' }).click();
  await expect(page.getByText(`${GATEWAY} is now used`)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(form).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(services).toHaveCount(0);
  // Messages stay at the top right until they are closed, also over a button.
  await dismissQuota(page);
  await panel(page, 'Who does it');
  await expect(search).toBeFocused();
  await expect(groups).toHaveCount(3);
  await search.fill('test gateway');
  await expect(groups).toHaveCount(1);
  await expect(providerGroup(page, GATEWAY)).toContainText(MODEL);
  await expect(add).toBeVisible();
});

test('a different provider list clears the previous tool test', async ({ page, world, provider }) => {
  await prepare(page, world, provider.url);
  provider.outcome = 'no';
  await description(page).fill('Update the shop');
  const choices = await panel(page, 'Who does it');
  await choices.getByRole('button', { name: GATEWAY, exact: true }).click();
  const group = providerGroup(page, GATEWAY);
  await expect(group.getByRole('button', { name: MODEL, exact: true })).toBeVisible();
  await group.getByRole('button', { name: CLOUD, exact: true }).click();
  await shut(page, choices);
  await testModel(page, true);
  await expect(page.locator('.task-route-status')).toContainText('Try again');
  provider.models = [CLOUD, 'another-model'];
  const who = await panel(page, 'Who does it');
  await who.getByRole('button', { name: GATEWAY, exact: true }).click();
  await expect(providerGroup(page, GATEWAY)).toContainText('another-model');
  await shut(page, who);
  await expect(page.locator('.task-route-status')).not.toContainText('Try again');
  await expect(startButton(page)).toBeEnabled();
  expect(provider.turns).toBe(0);
});
