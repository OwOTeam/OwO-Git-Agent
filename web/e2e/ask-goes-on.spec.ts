import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check } from './checks';
import { call, expect, open, openView, test, useModel, type Model, type World } from './world';

const toggle = (page: Page) => page.getByRole('button', { name: 'Ask AI', exact: true });
const question = (page: Page) => page.getByLabel('Your question');
const stop = (page: Page) => page.getByRole('button', { name: 'Stop', exact: true });
const answer = (page: Page) => page.locator('.answer').last();
const ready = 'The answer for shop is ready';
const waiting = 'AI is waiting for your approval in shop';
const see = (page: Page) => page.getByRole('button', { name: 'View conversation' });
const first = 'There is one';
const whole = first + ' new file.';

async function choose(page: Page, name: string) {
  await page.getByRole('button', { name: new RegExp(`^${name}`) }).first().click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(name);
}

async function start(page: Page, world: World, model: Model, tree = false) {
  const shop = world.repo('shop');
  shop.write('menu.txt', 'soup\n');
  shop.commit('feat: a menu');
  if (tree) shop.git('worktree', 'add', '-q', '-b', 'topic', join(shop.path, '..', 'work'));
  const other = world.repo('other');
  other.write('a.txt', 'a\n');
  other.commit('feat: start');
  await open(page, world, [shop, other]);
  await useModel(page, model);
  await choose(page, 'shop');
  model.reply = whole;
  return shop;
}

async function ask(page: Page, text = 'What is new?') {
  await toggle(page).click();
  await question(page).fill(text);
  await question(page).press('Enter');
  await expect(stop(page)).toBeVisible();
}

test('returning from a page, a closed panel and another project shows the same answer and tools', async ({ page, world, model, ui }) => {
  await start(page, world, model);
  const release = model.hold();
  model.rounds = [[{ name: 'read_file', input: { path: 'menu.txt' } }]];
  await ask(page);
  await expect(answer(page)).toHaveText(first);
  await openView(page, 'History');
  if (ui === 'glass') await toggle(page).click();
  await expect(answer(page)).toHaveText(first);
  await toggle(page).click();
  await expect(question(page)).toHaveCount(0);
  await toggle(page).click();
  await expect(answer(page)).toHaveText(first);
  await choose(page, 'other');
  await choose(page, 'shop');
  await toggle(page).click();
  await expect(answer(page)).toHaveText(first);
  await expect(page.getByRole('list', { name: 'Looked at 1 thing' })).toContainText('menu.txt');
  await expect(question(page)).toHaveValue('');
  await expect(stop(page)).toBeVisible();
  await question(page).fill('Next question for this conversation');
  release();
  await expect(answer(page)).toHaveText(whole);
  await expect(stop(page)).toHaveCount(0);
  await expect(question(page)).toHaveValue('Next question for this conversation');
  await page.getByRole('button', { name: 'New conversation' }).click();
  await expect(question(page)).toHaveValue('');
  await expect(page.getByText(ready)).toHaveCount(0);
  expect(model.requests).toHaveLength(2);
  expect(model.left).toBe(0);
});

test('the completion notice opens the right project and conversation, ready to continue', async ({ page, world, model, ui }) => {
  await start(page, world, model);
  const release = model.hold();
  await ask(page);
  await expect(answer(page)).toHaveText(first);
  await choose(page, 'other');
  release();
  await expect(page.getByText(ready)).toBeVisible();
  await check(page, `${ui}-ask-ready`);
  await see(page).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('shop');
  await expect(page.getByRole('heading', { name: 'What is new?' })).toBeVisible();
  await expect(answer(page)).toHaveText(whole);
  await question(page).fill('Go on');
  model.reply = 'A second answer';
  await question(page).press('Enter');
  await expect(answer(page)).toHaveText(model.reply);
  expect(model.requests.at(-1)).toContain(whole);
});

test('a tool waits while away, asks only once, and runs only after a click', async ({ page, world, model, ui }) => {
  const shop = await start(page, world, model);
  model.rounds = [[{ name: 'propose_git', input: { args: ['switch', '-c', 'feat/hello'] } }]];
  // Let the request reach the service only after the panel has closed.
  let go = () => {};
  const wait = new Promise<void>((done) => (go = done));
  await page.route('**/assist/chat', async (route) => {
    await wait;
    await route.continue();
  });
  let decisions = 0;
  page.on('request', (request) => {
    if (request.url().includes('/chat-questions/')) decisions++;
  });
  await ask(page, 'Please make a branch.');
  await toggle(page).click();
  await expect(question(page)).toHaveCount(0);
  go();
  await expect(page.getByText(waiting)).toBeVisible();
  await check(page, `${ui}-ask-waiting`);
  await see(page).click();
  const proposal = page.getByRole('alert').filter({ hasText: 'The AI wants to:' });
  await expect(proposal).toContainText('git switch -c feat/hello');
  await choose(page, 'other');
  await expect(page.getByText(waiting)).toHaveCount(0);
  await choose(page, 'shop');
  await toggle(page).click();
  await expect(proposal).toContainText('git switch -c feat/hello');
  expect(decisions).toBe(0);
  expect(shop.git('branch', '--show-current')).toBe('main');
  await proposal.getByRole('button', { name: 'Go ahead' }).click();
  await expect(answer(page)).toHaveText(whole);
  expect(decisions).toBe(1);
  expect(shop.git('branch', '--show-current')).toBe('feat/hello');
});

test('a worktree shares the question, progress and stop button with its home', async ({ page, world, model }) => {
  await start(page, world, model, true);
  const release = model.hold();
  await page.getByRole('list', { name: 'Worktrees of shop' }).getByRole('button', { name: 'topic' }).click();
  await ask(page);
  await expect(answer(page)).toHaveText(first);
  await question(page).fill('My next question');
  await choose(page, 'shop');
  await toggle(page).click();
  await expect(answer(page)).toHaveText(first);
  await expect(question(page)).toHaveValue('My next question');
  await stop(page).click();
  await expect.poll(() => model.left).toBe(1);
  release();
  await expect(question(page)).toHaveValue('My next question');
  await expect(page.locator('.answer')).toHaveCount(0);
  expect(model.requests).toHaveLength(1);
});

for (const policy of ['ask', 'local_only']) {
  test(`changing cloud permission to ${policy} stops the hidden request`, async ({ page, world, model }) => {
    await start(page, world, model);
    const { projects } = await call(page, 'GET', '/projects');
    const shop = projects.find((project: { name: string }) => project.name === 'shop');
    // A cloud model behind a local address. The only server is the stand-in.
    await call(page, 'PUT', '/providers/custom', { base_url: model.url, model: 'large:cloud', key: null });
    await call(page, 'PUT', `/projects/${shop.id}`, { ...shop, ai_policy: 'allow' });
    await page.reload();
    const release = model.hold();
    await ask(page);
    await expect(answer(page)).toHaveText(first);
    await choose(page, 'other');
    await page.getByRole('button', { name: /^shop/ }).first().click({ button: 'right' });
    await page.getByRole('menuitem', { name: 'Project settings' }).click();
    await page.getByLabel('AI and the code of this project').selectOption(policy);
    await page.getByRole('button', { name: 'Save', exact: true }).click();
    await expect.poll(() => model.left).toBe(1);
    release();
    await choose(page, 'shop');
    await toggle(page).click();
    await expect(question(page)).toHaveValue('What is new?');
    await expect(stop(page)).toHaveCount(0);
    await expect(page.getByText(ready)).toHaveCount(0);
  });
}

test('a failure names the project and restores its question without touching another project', async ({ page, world, model }) => {
  await start(page, world, model);
  let go = () => {};
  const wait = new Promise<void>((done) => (go = done));
  await page.route('**/assist/chat', async (route) => {
    await wait;
    await route.fulfill({ contentType: 'application/x-ndjson', body: '{"type":"error","error":{"code":"ai_interrupted"}}\n' });
  });
  await ask(page);
  await choose(page, 'other');
  await toggle(page).click();
  await question(page).fill('Other draft');
  go();
  await expect(page.getByRole('alert').filter({ hasText: 'The answer stopped' })).toContainText('shop');
  await expect(question(page)).toHaveValue('Other draft');
  await choose(page, 'shop');
  await toggle(page).click();
  await expect(question(page)).toHaveValue('What is new?');
});
