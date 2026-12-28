import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { agentsOf } from './atWork';
import { check, colourOf, settled } from './checks';
import { call, expect, open, speak, test, type World } from './world';
import { desk, desks, dismissQuota, needs } from './workshop';

const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');
const settingsOf = (world: World) => join(agentsOf(world), 'settings.json');

test.beforeEach(({ world }) => {
  // Hooks go through a shell that Windows does not have.
  test.skip(process.platform === 'win32');
  world.env.OWO_GIT_AGENT_CLAUDE = join(AGENTS, 'claude');
  world.env.OWO_GIT_AGENT_CODEX = join(AGENTS, 'codex');
});

/** Runs the hook exactly as Claude Code finds it in its settings. */
function hook(world: World, event: string, more: object = {}) {
  const { hooks } = JSON.parse(readFileSync(settingsOf(world), 'utf8'));
  const input = { command: 'npm test', description: 'Try the title' };
  const message = { hook_event_name: event, session_id: 'typo', cwd: join(world.folder, 'title'), tool_name: 'Bash', tool_use_id: 't1', tool_input: input, ...more };
  const env = { ...process.env, OWO_GIT_AGENT_HOME: join(world.folder, 'home') };
  const done = spawnSync('/bin/sh', ['-c', hooks[event][0].hooks[0].command], { input: JSON.stringify(message), env, encoding: 'utf8' });
  expect([done.status, done.stdout, done.stderr]).toEqual([0, '', '']);
}

async function settings(page: Page, words: { settings: string; section: string }) {
  await page.getByRole('button', { name: words.settings, exact: true }).first().click();
  await page.getByRole('tab', { name: words.section }).click();
}

/** It moves only when the service has agreed, so `check` would complain. */
async function follow(page: Page, label: string, on: boolean) {
  const knob = page.getByRole('switch', { name: label });
  await knob.click();
  await expect(knob).toBeChecked({ checked: on });
}

/** A question only counts after 6 seconds: most permissions are given at once. */
const ASKED = { timeout: 15_000 };

const ENGLISH = { settings: 'Settings', section: 'AI services' };

test('nothing is written before the user has seen it, and all of it goes again', async ({ page, world }) => {
  await open(page, world, [world.repo('shop')]);
  await settings(page, ENGLISH);
  const list = page.getByRole('list', { name: 'Follow agents outside of this program' });
  const claude = list.getByRole('listitem').filter({ hasText: 'Claude Code' });
  await expect(claude).toContainText('Not connected');
  await claude.getByRole('button', { name: 'Connect Claude Code…' }).click();
  const asked = page.getByRole('dialog', { name: 'Connect Claude Code' });
  await expect(asked).toContainText(settingsOf(world));
  await expect(asked.getByRole('region', { name: 'What is added' })).toContainText('agent-step claude');
  await asked.getByRole('button', { name: 'Cancel' }).click();
  expect(existsSync(settingsOf(world))).toBe(false);

  await claude.getByRole('button', { name: 'Connect Claude Code…' }).click();
  const agents = await call(page, 'GET', '/agents/hooks/setup');
  await asked.getByRole('button', { name: 'Write it and connect' }).click();
  await expect(asked).toBeHidden();
  await expect(claude).toContainText('Connected');
  const entries = agents.find(({ agent }: { agent: string }) => agent === 'claude').entries;
  expect(readFileSync(settingsOf(world), 'utf8').trim()).toBe(entries);
  await claude.getByRole('button', { name: 'Disconnect Claude Code' }).click();
  await expect(claude).toContainText('Not connected');
  expect(readFileSync(settingsOf(world), 'utf8')).toBe('{}\n');
});

test('a desk waits until the user has answered, and is right at once', async ({ page, world }) => {
  await desks(page, world);
  const typo = desk(page, 'Repair a typing error');
  await expect(typo).not.toContainText('Live');
  await follow(page, 'Follow live', true);
  // Nobody tells anything yet, and the page says so.
  await page.getByRole('button', { name: 'Connect an agent' }).click();
  const target = page.getByRole('region', { name: 'Follow agents outside of this program' });
  await expect(target).toBeFocused();
  await expect(target.getByRole('heading').first()).toBeInViewport();
  await expect(target).toHaveClass(/settings-target/);
  await expect(target).not.toHaveClass(/settings-target/);
  await page.keyboard.press('Escape');
  await call(page, 'PUT', '/agents/claude/hook', { on: true });
  await expect(typo).toContainText('Updated seconds ago');

  hook(world, 'PreToolUse');
  // Sooner than the page reads by itself.
  await expect(typo).toContainText('Live', { timeout: 4_000 });
  hook(world, 'PermissionRequest');
  await expect(typo).toContainText('Asked you, and nothing has been heard since', ASKED);
  expect(await colourOf(typo.locator('.desk__top .tag, .desk__top .badge'))).toBe('orange');
  const wish = needs(page).getByRole('listitem').filter({ hasText: 'Repair a typing error' });
  // The button names what it does, and beside it stands what happens then.
  await expect(wish).toContainText('this reminder goes away');
  await dismissQuota(page);
  await wish.getByRole('button', { name: 'Mark as answered' }).click();
  await expect(wish).toHaveCount(0);
  await expect(typo).toContainText('Working');
  hook(world, 'Stop');
  await expect(typo).toContainText('Done', { timeout: 4_000 });
  // From then on it does not matter how old the news are.
  await expect(typo).not.toContainText('Live');
  await expect(typo).not.toContainText('Updated seconds ago');
  await follow(page, 'Follow live', false);
});

test('the list of agents outside names who tells something, and ends it', async ({ page, world }) => {
  await open(page, world, [world.repo('shop')]);
  const { projects } = await call(page, 'GET', '/projects');
  // A message about little credit would lie on the buttons, sooner or later.
  await call(page, 'PUT', '/plans/claude', { watched: false });
  await call(page, 'PUT', '/plans/codex', { watched: false });
  await call(page, 'PUT', '/agents/claude/hook', { on: true });
  await call(page, 'PUT', `/projects/${projects[0].id}/follow`, { on: true });
  await dismissQuota(page);
  await settings(page, ENGLISH);
  await page.getByRole('button', { name: 'Show the list' }).click();
  const list = page.getByRole('dialog', { name: 'Agents that use this program' });
  const agents = list.getByRole('region', { name: 'Agents with a hook' });
  const followed = list.getByRole('region', { name: 'Followed projects' });
  await expect(agents.locator('summary')).toContainText('Claude Code');
  await expect(followed.locator('summary')).toContainText('shop');
  await expect(agents.getByRole('listitem')).toHaveCount(0);
  await expect(followed.getByRole('listitem')).toHaveCount(0);
  await agents.locator('summary').click();
  await expect(agents.getByRole('listitem')).toHaveText(/Claude Code/);
  await settled(page);
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: 'Show the list' }).click();
  await expect(agents.getByRole('listitem')).toHaveText(/Claude Code/);
  await expect(followed.getByRole('listitem')).toHaveCount(0);
  await followed.locator('summary').click();
  await expect(followed.getByRole('listitem')).toHaveText(/shop/);
  await followed.getByRole('button', { name: 'Stop following “shop”' }).click();
  await expect(followed).toHaveCount(0);
  await agents.getByRole('button', { name: 'Disconnect Claude Code' }).click();
  await expect(agents).toHaveCount(0);
  expect(readFileSync(settingsOf(world), 'utf8')).toBe('{}\n');
  expect(await call(page, 'GET', '/agents/hooks')).toMatchObject({ projects: [] });
});

const WORDS = {
  'zh-CN': { settings: '设置', section: 'AI 服务', connect: '接上 Claude Code…', codex: '接上 Codex…', write: '写入并接上', on: '已接上', follow: '实时跟随', asked: '问过你', typo: 'Repair a typing error', list: '看清单', visits: '使用本程序的智能体' },
  de: { settings: 'Einstellungen', section: 'KI-Dienste', connect: 'Claude Code verbinden …', codex: 'Codex verbinden …', write: 'Schreiben und verbinden', on: 'Verbunden', follow: 'Live folgen', asked: 'Hat dich gefragt', typo: 'Repair a typing error', list: 'Übersicht zeigen', visits: 'Agenten, die dieses Programm nutzen' },
};

for (const { language, scheme, width } of [
  { language: 'zh-CN', scheme: 'light', width: 1360 },
  { language: 'zh-CN', scheme: 'dark', width: 1360 },
  { language: 'de', scheme: 'light', width: 860 },
  { language: 'de', scheme: 'dark', width: 320 },
] as const) {
  test(`the switches and the desk fit in ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    const words = WORDS[language];
    const name = (part: string) => `follow-${part}-${ui}-${language}-${scheme}-${width}`;
    await page.emulateMedia({ colorScheme: scheme });
    await open(page, world, [world.repo('shop')]);
    await speak(page, language);
    await settings(page, words);
    await page.setViewportSize({ width, height: 860 });
    await page.getByRole('button', { name: words.connect }).click();
    await check(page, name('entries'));
    await page.getByRole('button', { name: words.write }).click();
    await expect(page.getByText(words.on, { exact: true })).toHaveCount(1);
    await page.getByRole('button', { name: words.codex }).click();
    await page.getByRole('button', { name: words.write }).click();
    await expect(page.getByText(words.on, { exact: true })).toHaveCount(2);
    await page.getByText(words.on, { exact: true }).last().scrollIntoViewIfNeeded();
    await check(page, name('connected'));
    const { projects } = await call(page, 'GET', '/projects');
    await call(page, 'PUT', `/projects/${projects[0].id}/follow`, { on: true });
    await page.getByRole('button', { name: words.list }).click();
    const list = page.getByRole('dialog', { name: words.visits });
    const summaries = list.locator('.visits__scroll > section summary');
    await expect(summaries).toHaveCount(2);
    await summaries.first().click();
    await summaries.last().click();
    await expect(list.getByRole('listitem')).toHaveCount(3);
    await check(page, name('list'));
  });

  test(`a waiting desk fits in ${language}, ${scheme}, ${width}`, async ({ page, world, ui }) => {
    const words = WORDS[language];
    const name = (part: string) => `follow-${part}-${ui}-${language}-${scheme}-${width}`;
    await page.emulateMedia({ colorScheme: scheme });
    await desks(page, world, language);
    await page.setViewportSize({ width, height: 860 });
    await call(page, 'PUT', '/agents/claude/hook', { on: true });
    await follow(page, words.follow, true);
    await check(page, name('project'));
    hook(world, 'PreToolUse');
    hook(world, 'PermissionRequest');
    await expect(desk(page, words.typo)).toContainText(words.asked, ASKED);
    await check(page, name('waits'));
    await desk(page, words.typo).getByRole('button').first().click();
    await expect(page.getByRole('dialog', { name: words.typo })).toContainText(words.asked);
    await check(page, name('card'));
  });
}
