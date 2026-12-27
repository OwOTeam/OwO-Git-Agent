import type { Page } from '@playwright/test';
import { connect, stopAgents } from './agents';
import { check } from './checks';
import { call, expect, open, test, type Repo, type World } from './world';
import { desks, needs } from './workshop';

test.afterEach(stopAgents);

async function visitor(page: Page, world: World, repo: Repo, name = 'claude-code') {
  const agent = connect(page, world, repo.path);
  await agent.introduce({ name, version: '1' });
  return agent;
}

const question = (page: Page) => page.getByRole('dialog', { name: /^May a cloud model read the code of/ });
const refuse = (page: Page) => question(page).getByRole('button', { name: 'Deny this time' });
const allow = (page: Page) => question(page).getByRole('button', { name: 'Allow for this project' });
const project = async (page: Page) => (await call(page, 'GET', '/projects')).projects[0];

test('the first read waits, names are unverified and Enter refuses all waiting readers', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  repo.write('private-file.txt', 'private words');
  await open(page, world, [repo]);
  const a = await visitor(page, world, repo);
  const b = await visitor(page, world, repo, 'codex-mcp-client');
  const status = a.use('project_status');
  await expect(refuse(page)).toBeFocused();
  const { reads } = await call(page, 'GET', '/agents/requests');
  const url = new URL(`/api/v1/agents/reads/${reads[0].id}`, page.url());
  const unsigned = await page.request.post(url.href, { data: { decision: 'allow' } });
  expect(unsigned.status()).toBe(401);
  expect((await project(page)).ai_policy).toBe('ask');
  const board = b.use('board');
  await expect(question(page)).toContainText('Claude Code');
  await expect(question(page)).toContainText('Codex');
  await expect(question(page)).toContainText('shop');
  await expect(question(page)).toContainText('verified');
  await expect(question(page)).toContainText('over the internet without asking again');
  await expect(page.getByRole('dialog')).toHaveCount(1);
  expect(a.waits() && b.waits()).toBe(true);
  await check(page, `${ui}-consent-read`);
  await expect(refuse(page)).toBeFocused();
  await page.keyboard.press('Enter');
  for (const result of await Promise.all([status, board])) {
    expect(result.failed).toBe(true);
    expect(result.text).toContain('Do not ask again');
    expect(result.text).toContain('Settings → Permissions');
    expect(result.text).not.toContain('private');
  }
  await expect(question(page)).toHaveCount(0);
  expect((await project(page)).ai_policy).toBe('ask');
  expect(await a.use('board')).toEqual(await status);
  await expect(question(page)).toHaveCount(0);
});

test('the desks can reopen a question and a choice in Settings dismisses it', async ({ page, world }) => {
  const repo = await desks(page, world);
  const agent = await visitor(page, world, repo);
  const status = agent.use('project_status');
  await expect(refuse(page)).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(question(page)).toHaveCount(0);
  const row = needs(page).getByRole('listitem').filter({ hasText: 'Claude Code wants to read code' });
  await row.getByRole('button').press('Enter');
  await expect(refuse(page)).toBeFocused();
  const before = await project(page);
  await call(page, 'PUT', `/projects/${before.id}`, { ...before, ai_policy: 'allow' });
  await expect(question(page)).toHaveCount(0);
  await expect(row).toHaveCount(0);
  expect((await status).failed).toBe(false);
  expect((await agent.use('board')).failed).toBe(false);
});

test('a disconnect retracts one name, local models only remains in force', async ({ page, world }) => {
  const repo = world.repo('shop');
  await open(page, world, [repo]);
  const a = await visitor(page, world, repo);
  const b = await visitor(page, world, repo, 'other');
  void a.use('board');
  const status = b.use('project_status');
  await expect(question(page)).toContainText('Claude Code');
  await expect(question(page)).toContainText('other');
  a.giveUp();
  await expect(question(page)).not.toContainText('Claude Code');
  await question(page).getByRole('button', { name: 'Local models only' }).click();
  expect((await status).text).toContain('only local models');
  await expect(question(page)).toHaveCount(0);
  expect((await project(page)).ai_policy).toBe('local_only');
  expect((await a.use('board')).failed).toBe(true);
});

test('reading code and running a Git command require separate choices', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('price.txt', 'first');
  repo.commit('feat: price');
  repo.write('price.txt', 'next');
  repo.git('add', 'price.txt');
  await open(page, world, [repo]);
  const agent = await visitor(page, world, repo);
  await page.keyboard.press('Control+,');
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true });
  await expect(settings).toBeVisible();
  const result = agent.use('request_git', { arguments: { args: ['commit', '-m', 'fix: price'] } });
  await expect.poll(async () => (await call(page, 'GET', '/agents/requests')).reads.length).toBe(1);
  await expect(page.getByRole('dialog')).toHaveCount(1);
  await page.keyboard.press('Escape');
  await expect(allow(page)).toBeEnabled();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Tab');
  await expect(allow(page)).toBeFocused();
  await page.keyboard.press('Enter');
  const command = page.getByRole('dialog', { name: /^Claude Code wants to: / });
  await expect(command).toContainText("git commit -m 'fix: price'");
  await expect(command.getByRole('button', { name: 'No', exact: true })).toBeFocused();
  await page.keyboard.press('Enter');
  expect((await result).text).toContain('said no');
  expect((await project(page)).ai_policy).toBe('allow');
  expect(repo.git('log', '-1', '--format=%s').trim()).toBe('feat: price');
});
