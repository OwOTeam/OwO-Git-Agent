import type { Page } from '@playwright/test';
import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { check, settled } from './checks';
import { NAME, prepare, project, question, settings, shop } from './pack';
import { call, expect, open, test, type World } from './world';

const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');
const SKILL = join('.claude/skills', NAME, 'SKILL.md');

/** Both agents are on this computer. The stand-ins keep their settings in this folder. */
function both(world: World, more: object = {}) {
  prepare(world, ['.claude', '.codex'], more);
  world.env.OWO_GIT_AGENT_CLAUDE = join(AGENTS, 'claude');
  world.env.OWO_GIT_AGENT_CODEX = join(AGENTS, 'codex');
}

const file = (world: World, name: string) => join(world.folder, 'home', name);
const tools = (page: Page) => question(page).getByRole('group', { name: 'Let them use this program, too?' });
const connected = async (page: Page) =>
  Object.fromEntries((await call(page, 'GET', '/agents/tools')).map((item: { agent: string; connected: boolean }) => [item.agent, item.connected]));

test('the tools come with the skill, and only for the agents that were chosen', async ({ page, world }) => {
  both(world);
  await open(page, world, [shop(world, 'one'), shop(world, 'two')]);
  await expect(tools(page).getByRole('checkbox')).toHaveCount(2);
  // Another program is changed only if the user says so.
  for (const box of await tools(page).getByRole('checkbox').all()) await expect(box).not.toBeChecked();
  await expect(tools(page)).toContainText('In all projects, agents can see the board');
  await expect(tools(page)).toContainText('You’ll be asked before an agent reads this project’s code.');
  await tools(page).getByRole('checkbox', { name: 'Codex' }).check();
  await question(page).getByRole('button', { name: 'Install skill', exact: true }).click();
  await expect(question(page)).toBeHidden();
  await expect(page.getByText('Installed. New conversations will use it.')).toBeVisible();
  await expect(page.getByText('Codex is connected. It works in new conversations.')).toBeVisible();
  expect(await connected(page)).toEqual({ antigravity: false, codex: true, claude: false });
  expect(readFileSync(file(world, 'tools-codex'), 'utf8')).toMatch(/^mcp add owo-git-agent -- \S+ mcp$/);

  // Codex has them now, so only the other one is left to ask about.
  await project(page, 'two').click();
  await expect(tools(page).getByRole('checkbox')).toHaveCount(1);
  await expect(tools(page).getByRole('checkbox', { name: 'Claude Code' })).toBeVisible();
  // The skill alone leaves the agents as they are.
  await question(page).getByRole('button', { name: 'Install skill', exact: true }).click();
  await expect(question(page)).toBeHidden();
  expect(await connected(page)).toEqual({ antigravity: false, codex: true, claude: false });
});

test('one that fails does not stop the others, and can be tried again', async ({ page, world }) => {
  both(world);
  const repo = shop(world);
  writeFileSync(file(world, 'unreadable-codex'), '');
  await open(page, world, [repo]);
  await expect(tools(page).getByRole('checkbox')).toHaveCount(2);
  for (const box of await tools(page).getByRole('checkbox').all()) await box.check();
  await question(page).getByRole('button', { name: 'Install skill', exact: true }).click();
  const left = page.getByRole('dialog', { name: 'Skill pack of OwO! Git Agent' });
  await expect(left).toContainText('The skill pack is installed, but some agents still need connecting');
  await expect(left).toContainText('Not connected');
  await expect(left.getByRole('checkbox', { name: /^Claude Code/ })).toBeDisabled();
  expect(repo.read(SKILL)).toContain('name: work-with-owo-git-agent');
  expect(await connected(page)).toEqual({ antigravity: false, codex: false, claude: true });
  expect(existsSync(file(world, 'tools-codex'))).toBe(false);

  rmSync(file(world, 'unreadable-codex'));
  await left.getByRole('button', { name: 'Try again' }).click();
  await expect(left).toBeHidden();
  expect(await connected(page)).toEqual({ antigravity: false, codex: true, claude: true });
});

test('the settings connect and disconnect, and say where it does not work', async ({ page, world }) => {
  both(world, { offer_skill_pack: false });
  await open(page, world, [shop(world)]);
  await settings(page);
  const list = page.getByRole('region', { name: 'Agents that may use this program' });
  await expect(list.getByRole('listitem')).toHaveCount(2);
  const toggle = list.getByRole('switch', { name: 'Let Claude Code use this program' });
  await toggle.click();
  await expect(toggle).toBeChecked();
  expect(await connected(page)).toEqual({ antigravity: false, codex: false, claude: true });
  // For all of the user's projects, not only for the folder it was started in.
  expect(readFileSync(file(world, 'tools-claude'), 'utf8')).toContain('--scope user');
  await toggle.click();
  await expect(toggle).not.toBeChecked();
  expect(await connected(page)).toEqual({ antigravity: false, codex: false, claude: false });

  const only = 'This project only allows local models, so it does not work here.';
  await expect(list).not.toContainText(only);
  const entry = (await call(page, 'GET', '/projects')).projects[0];
  await call(page, 'PUT', `/projects/${entry.id}`, { ...entry, ai_policy: 'local_only' });
  await page.reload();
  await settings(page);
  await page.getByRole('combobox', { name: 'Show skills for' }).selectOption('shop');
  await expect(list).toContainText(only);
});

/** As an older version of the program has connected Claude Code: without a word about the time. */
function forgetLimit(world: World) {
  const place = file(world, 'agents/claude/.claude.json');
  const settings = JSON.parse(readFileSync(place, 'utf8'));
  delete settings.mcpServers['owo-git-agent'].timeout;
  writeFileSync(place, JSON.stringify(settings));
  return () => JSON.parse(readFileSync(place, 'utf8')).mcpServers['owo-git-agent'];
}

test('Claude Code that was connected before gets a time, too, if the user wants it', async ({ page, world }) => {
  both(world, { offer_skill_pack: false });
  await open(page, world, [shop(world)]);
  await call(page, 'PUT', '/agents/claude/tools', {});
  const entry = forgetLimit(world);
  await settings(page);
  const list = page.getByRole('region', { name: 'Agents that may use this program' });
  await expect(list).toContainText('It does not say how long it waits for you.');
  expect(entry().timeout).toBeUndefined();
  await list.getByRole('button', { name: 'Make it 10 minutes' }).click();
  await expect(list).not.toContainText('It does not say how long');
  expect(entry()).toMatchObject({ args: ['mcp'], timeout: 1_800_000 });
});

for (const [language, theme, width] of [
  ['en', 'light', 1360],
  ['zh-CN', 'dark', 1360],
  ['zh-CN', 'light', 860],
  ['de', 'dark', 860],
  ['de', 'light', 320],
  ['zh-CN', 'dark', 320],
] as const) {
  const name = `${language}-${theme}-${width}`;
  test(`the question about the tools looks right: ${name}`, async ({ page, world, ui }) => {
    both(world, { language, theme });
    writeFileSync(file(world, 'unreadable-codex'), '');
    await page.setViewportSize({ width, height: 860 });
    await open(page, world, [shop(world, 'a-shop-with-a-rather-long-name')]);
    const window = page.locator('dialog[open]');
    // The question about the skill has boxes as well, each with a folder.
    const own = { has: page.getByRole('checkbox'), hasNotText: '/skills/' };
    const boxes = window.locator('fieldset').filter(own).getByRole('checkbox');
    await expect(boxes).toHaveCount(2);
    for (const box of await boxes.all()) await box.check();
    await boxes.last().scrollIntoViewIfNeeded();
    await settled(page);
    await check(page, `${ui}-tools-${name}-1-question`);
    await window.locator('button:has(.lucide-download)').click();
    await expect(window.locator('button:has(.lucide-refresh-cw)')).toBeVisible();
    await expect(boxes.first()).toBeEnabled();
    await settled(page);
    await check(page, `${ui}-tools-${name}-2-left`);
    forgetLimit(world);
    await page.reload();
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
    const gear = page.locator('[data-tour="settings"]:visible');
    if (!(await gear.count())) await page.locator('button:has(.lucide-panel-left, .lucide-menu):visible').first().click();
    await gear.click();
    await page.getByRole('tab', { name: language === 'zh-CN' ? '技能包' : 'Skills' }).click();
    const last = page.locator('section[aria-label] > .pack-places');
    await expect(last.locator('li')).toHaveCount(2);
    await last.scrollIntoViewIfNeeded();
    await settled(page);
    await check(page, `${ui}-tools-${name}-3-settings`);
  });
}
