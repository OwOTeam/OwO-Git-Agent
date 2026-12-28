import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { check, colourOf, settled } from './checks';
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

test('only the failed lookup explains itself, also after reopening the conversation', async ({ page, world, model, ui }) => {
  const shop = await start(page, world, model);
  const path = 'crates/domain/src/model.rs';
  shop.write(path, 'pub struct Item;\n');
  shop.commit('feat: a model');
  const release = model.hold();
  model.rounds = [[
    { name: 'read_file', input: { path: 'absent.txt' } },
    { name: 'read_file', input: { path: './MENU.txt' } },
    { name: 'read_file', input: { path: 'src/model.rs' } },
  ]];
  await ask(page);
  await expect(answer(page)).toHaveText(first);
  const title = 'Looked at 3 things';
  const rows = page.getByRole('list', { name: title }).getByRole('listitem');
  const failed = rows.first().getByRole('button', { name: 'failed' });
  const tip = page.getByRole('tooltip');
  const reason = 'This file is missing from the project.';
  const expanded = rows.first().locator('.looked-reason');
  await expect(rows.nth(1).locator('code')).toHaveText('menu.txt');
  await expect(rows.last().locator('code')).toHaveText(path);
  await expect(rows.getByRole('button')).toHaveCount(1);
  await expect(failed).toHaveAttribute('aria-expanded', 'false');
  await failed.hover();
  await expect(tip).toHaveText(reason);
  await expect(expanded).toHaveCount(0);
  await failed.click();
  await expect(tip).toHaveCount(0);
  await expect(failed).toHaveAttribute('aria-expanded', 'true');
  await expect(expanded).toHaveText(reason);
  await check(page, `${ui}-ask-file-missing`);
  await failed.click();
  await expect(expanded).toHaveCount(0);
  release();
  await expect(answer(page)).toHaveText(whole);
  await expect(stop(page)).toHaveCount(0);
  await page.getByText(title).click();
  await settled(page);
  await page.keyboard.press('Tab');
  await expect(failed).toBeFocused();
  await expect(tip).toHaveText(reason);
  await failed.press('Enter');
  await expect(expanded).toHaveText(reason);
  await failed.press('Enter');
  await expect(failed).toHaveAttribute('aria-expanded', 'false');
  await expect(expanded).toHaveCount(0);
  await page.reload();
  await choose(page, 'shop');
  await toggle(page).click();
  await page.getByRole('button', { name: 'Earlier conversations' }).click();
  await page.getByRole('button', { name: /^What is new\?/ }).click();
  await page.getByText(title).click();
  await failed.click();
  await expect(expanded).toHaveText(reason);
  await expect(rows.last().locator('code')).toHaveText(path);
  await page.setViewportSize({ width: 860, height: 720 });
  await check(page, `${ui}-ask-file-missing-again`);
});

test('only a real decision gets a personal label, and old results do not guess', async ({ page, world, model }) => {
  const shop = await start(page, world, model);
  model.rounds = [[
    { name: 'propose_git', input: { args: ['cat', 'hello.txt'] } },
    { name: 'propose_git', input: { args: ['add', 'hello.txt'] } },
    { name: 'propose_git', input: { args: ['switch', '-c', 'topic'] } },
  ]];
  await ask(page);
  const prompt = page.getByRole('alert').filter({ hasText: 'The AI wants to:' });
  await expect(prompt).toContainText('git switch -c topic');
  await prompt.getByRole('button', { name: 'Don’t' }).click();
  await expect(answer(page)).toHaveText(whole);
  expect(shop.git('branch', '--show-current')).toBe('main');
  const title = 'Looked at 3 things';
  const rows = page.getByRole('list', { name: title }).getByRole('listitem');
  await page.getByText(title).click();
  await rows.first().getByRole('button', { name: 'failed' }).click();
  await expect(rows.first()).toContainText('This program does not allow this command.');
  await rows.nth(1).getByRole('button', { name: 'failed' }).click();
  await expect(rows.nth(1)).toContainText('This file is missing from the project.');
  await rows.last().getByRole('button', { name: 'You declined' }).click();
  await expect(rows.last().locator('.looked-reason')).toHaveText('You declined');
  expect(await colourOf(rows.first().locator('.tag, .badge'))).toBe('orange');
  expect(await colourOf(rows.last().locator('.tag, .badge'))).toBe('grey');

  await page.route('**/api/v1/projects/*/chats/*', async (route) => {
    const response = await route.fetch();
    const chat = await response.json();
    delete chat.messages[1].reasons;
    await route.fulfill({ response, json: chat });
  });
  await page.getByRole('button', { name: 'Earlier conversations' }).click();
  await page.getByRole('button', { name: /^What is new\?/ }).click();
  await page.getByText(title).click();
  await expect(rows.last()).toContainText('refused');
  await expect(rows.getByRole('button')).toHaveCount(0);
  await expect(rows.locator('.looked-arrow')).toHaveCount(0);
});

test.describe('a touch screen', () => {
  test.use({ hasTouch: true });

  test('a tap opens and closes the matching paths', async ({ page, world, model, ui }) => {
    const shop = await start(page, world, model);
    for (const folder of ['a', 'b', 'c', 'd', 'e', 'f']) {
      shop.write(`${folder}/a-long-folder-name-that-cannot-fit-in-the-panel/src/model.rs`, 'struct Part;\n');
    }
    shop.commit('feat: several models');
    model.rounds = [[{ name: 'read_file', input: { path: 'src/model.rs' } }]];
    const release = model.hold();
    await ask(page);
    await expect(answer(page)).toHaveText(first);
    await page.setViewportSize({ width: 860, height: 720 });
    const row = page.getByRole('list', { name: 'Looked at 1 thing' }).getByRole('listitem');
    const failed = row.getByRole('button', { name: 'failed' });
    const matches = row.locator('.looked-reason code');
    await failed.tap();
    await expect(matches).toHaveCount(5);
    await expect(matches.first()).toContainText('/src/model.rs');
    await expect(page.getByRole('tooltip')).toHaveCount(0);
    await check(page, `${ui}-ask-file-choices`);
    await failed.tap();
    await expect(matches).toHaveCount(0);
    release();
    await expect(answer(page)).toHaveText(whole);
  });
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
