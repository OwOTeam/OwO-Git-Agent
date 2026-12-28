import type { Page } from '@playwright/test';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { stopAgents } from './agents';
import { check } from './checks';
import { permitCode, permissions, project, reader, sharing } from './sharing';
import { call, expect, open, speak, test } from './world';
import { desks, needs, workshop } from './workshop';

test.afterEach(stopAgents);

const talk = (id: string) => ({ arguments: { agent: 'claude', id } });
const dialog = (page: Page) => page.getByRole('dialog', { name: /^Allow access to this conversation in / });
const button = (page: Page, name: string) => dialog(page).getByRole('button', { name, exact: true });

test('only the signed-in page can allow sharing, and disabled sources never prompt', async ({ page, world }) => {
  const repo = workshop(world);
  await open(page, world, [repo]);
  const url = new URL('/api/v1/agents/sharing', page.url()).href;
  expect((await page.request.get(url)).status()).toBe(401);
  expect((await page.request.post(url, { data: { level: 'ask' } })).status()).toBe(401);
  await expect(call(page, 'POST', '/agents/sharing', { level: null })).rejects.toThrow();
  expect((await sharing(page)).all).toBe('first');
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, read_claude: false, read_codex: false });
  const agent = await reader(page, world, repo);
  const list = await agent.use('talks');
  expect(list.failed).toBe(true);
  expect(list.text).toContain('has not enabled reading conversations');
  expect(await agent.use('talk', talk('lead'))).toEqual(list);
  expect(await agent.use('talk', talk('missing'))).toEqual(list);
  expect((await call(page, 'GET', '/agents/requests')).reads).toEqual([]);
  await expect(page.getByRole('dialog')).toHaveCount(0);
});

test('the conversation prompt and desk reminder expire together', async ({ page, world }) => {
  world.env.OWO_GIT_AGENT_CODEX = join(import.meta.dirname, '../../crates/engine/tests/agents/codex');
  const folder = join(world.folder, 'home/agents/codex');
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, 'config.toml'), '[mcp_servers.owo-git-agent]\ntool_timeout_sec = 22\n');
  const repo = await desks(page, world);
  const agent = await reader(page, world, repo);
  const answer = agent.use('talk', talk('lead'));
  const code = page.getByRole('dialog', { name: /^May a cloud model read the code of/ });
  await code.getByRole('button', { name: 'Allow for this project' }).click();
  await expect(dialog(page)).toBeVisible();
  const result = await answer;
  expect(result.failed).toBe(true);
  expect(result.text).toContain('expired');
  await expect(dialog(page)).toHaveCount(0);
  await expect(needs(page).getByText('Codex wants to read a conversation')).toHaveCount(0);
  await page.locator('.visit-notice').click();
  await page.locator('.visits__groups > li summary').first().click();
  await expect(page.getByText('The permission request expired.')).toBeVisible();
});

test('the desk reopens the second question and temporary access ends when revoked', async ({ page, world, ui }) => {
  const repo = await desks(page, world);
  const agent = await reader(page, world, repo);
  const answer = agent.use('talk', talk('lead'));
  const code = page.getByRole('dialog', { name: /^May a cloud model read the code of/ });
  await expect(code).toContainText('Codex');
  await expect(code).not.toContainText('Notepad 2.0');
  const deadline = (await call(page, 'GET', '/agents/requests')).reads[0].ends;
  await code.getByRole('button', { name: 'Allow for this project' }).click();
  await expect(button(page, 'Do not allow')).toBeFocused();
  expect((await call(page, 'GET', '/agents/requests')).reads[0].ends).toBe(deadline);
  await expect(dialog(page)).toContainText('Codex');
  await expect(dialog(page)).toContainText('verified');
  await expect(dialog(page)).toContainText('Claude Code');
  await expect(dialog(page)).toContainText('Notepad 2.0');
  await expect(dialog(page)).toContainText('requesting agent’s model');
  await expect(dialog(page)).not.toContainText('Bring the notepad');
  expect(agent.waits()).toBe(true);
  await check(page, `${ui}-share-request`);
  await page.keyboard.press('Escape');
  const row = needs(page).getByRole('listitem').filter({ hasText: 'Codex wants to read a conversation' });
  await expect(row).toContainText('Notepad 2.0');
  await check(page, `${ui}-share-desk`);
  await row.getByRole('button').press('Enter');
  await button(page, 'Only this once').click();
  expect((await answer).text).toContain('Bring the notepad');
  await expect(dialog(page)).toHaveCount(0);
  await expect(row).toHaveCount(0);
  expect((await agent.use('talk', talk('lead'))).failed).toBe(false);

  const other = agent.use('talk', talk('icons'));
  await expect(dialog(page)).toContainText('Icons for the places');
  await page.keyboard.press('Escape');
  const panel = await permissions(page);
  await expect(panel.getByRole('combobox', { name: 'Conversation sharing · notepad' })).toHaveValue('default');
  await panel.getByRole('button', { name: /^Revoke access and ask every time/ }).click();
  expect((await other).failed).toBe(true);
  const { id } = await project(page);
  await expect.poll(() => sharing(page)).toEqual({ all: 'first', projects: { [id]: 'each' }, active: [] });
  await page.keyboard.press('Escape');
  const again = agent.use('talk', talk('lead'));
  await expect(button(page, 'Do not allow')).toBeFocused();
  await page.keyboard.press('Enter');
  expect((await again).failed).toBe(true);
  expect((await agent.use('talk', talk('lead'))).failed).toBe(true);
  await expect(dialog(page)).toHaveCount(0);
});

test('listing is separate from sharing, and a project grant applies to a new connection', async ({ page, world }) => {
  const repo = workshop(world);
  await open(page, world, [repo]);
  const id = await permitCode(page);
  const first = await reader(page, world, repo);
  const list = await first.use('talks');
  expect(list.text).toContain('Notepad 2.0');
  expect(list.text).not.toContain('Bring the notepad');
  const read = first.use('talk', talk('lead'));
  await button(page, 'Allow for this project').click();
  expect((await read).failed).toBe(false);
  await expect(dialog(page)).toHaveCount(0);
  expect((await sharing(page)).projects).toEqual({ [id]: 'ask' });
  const next = await reader(page, world, repo);
  expect((await next.use('talk', talk('icons'))).failed).toBe(false);
  const panel = await permissions(page);
  const choice = panel.getByRole('combobox', { name: 'Conversation sharing · notepad' });
  await expect(choice).toHaveValue('ask');
  await choice.selectOption('each');
  await expect.poll(async () => (await sharing(page)).projects).toEqual({ [id]: 'each' });
  await page.keyboard.press('Escape');
  const unknown = next.use('talk', talk('missing'));
  await expect(dialog(page)).toContainText('missing');
  await button(page, 'Do not allow').click();
  expect(await unknown).toEqual(await next.use('talk', talk('icons')));
});

test('killing a bridge ends its grant and reconnecting asks again', async ({ page, world }) => {
  const repo = workshop(world);
  await open(page, world, [repo]);
  const id = await permitCode(page);
  const first = await reader(page, world, repo);
  const read = first.use('talk', talk('lead'));
  await button(page, 'Only this once').click();
  expect((await read).failed).toBe(false);
  expect((await sharing(page)).active).toEqual([id]);
  first.quit();
  await expect.poll(async () => (await sharing(page)).active).toEqual([]);
  const next = await reader(page, world, repo);
  const again = next.use('talk', talk('lead'));
  await button(page, 'Do not allow').click();
  expect((await again).failed).toBe(true);
});

test('the global default keeps project exceptions and excludes local-only projects', async ({ page, world, ui }) => {
  await open(page, world, [world.repo('shop'), world.repo('garden'), world.repo('local')]);
  const panel = await permissions(page);
  const choice = (name: string) => panel.getByRole('combobox', { name: `Conversation sharing · ${name}` });
  const all = panel.getByRole('combobox', { name: 'Default for all projects' });
  await expect(all).toHaveValue('first');
  await expect(choice('shop')).toHaveValue('default');
  await choice('shop').selectOption('each');
  await expect(choice('shop')).toHaveValue('each');
  await panel.getByRole('combobox', { name: 'Cloud models can read code · local' }).selectOption('local_only');
  await expect(choice('local')).toBeDisabled();
  await all.selectOption('ask');
  await expect(all).toHaveValue('ask');
  await expect(choice('shop')).toHaveValue('each');
  await expect(choice('shop')).toBeEnabled();
  await expect(choice('garden')).toHaveValue('default');
  await expect(choice('garden').locator('option:checked')).toContainText('Allow reading and questions');
  await expect(choice('local')).toHaveValue('closed');
  await check(page, `${ui}-share-settings`);
  await all.selectOption('first');
  await expect(choice('garden').locator('option:checked')).toContainText('Ask me the first time');
  await expect(choice('shop')).toHaveValue('each');
  await expect(choice('local')).toBeDisabled();
});

for (const [language, deny, once] of [['de', 'Nicht erlauben', 'Nur dieses Mal'], ['zh-CN', '不允许', '只这一次']] as const) {
  test(`a disconnect withdraws the conversation prompt in ${language}`, async ({ page, world, ui }) => {
    const repo = workshop(world);
    await open(page, world, [repo]);
    await permitCode(page);
    await speak(page, language);
    await page.setViewportSize({ width: 860, height: 860 });
    await page.emulateMedia({ colorScheme: 'dark' });
    const agent = await reader(page, world, repo);
    void agent.use('talk', talk('icons'));
    const prompt = page.getByRole('dialog').filter({ hasText: 'Icons for the places' });
    await expect(prompt.getByRole('button', { name: deny, exact: true })).toBeFocused();
    await expect(prompt.getByRole('button', { name: once, exact: true })).toBeEnabled();
    await check(page, `${ui}-share-${language}`);
    agent.quit();
    await expect(prompt).toHaveCount(0);
    await expect.poll(async () => (await sharing(page)).active).toEqual([]);
  });
}
