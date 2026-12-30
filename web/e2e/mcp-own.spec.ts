import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { check, settled } from './checks';
import { prepare, question, settings, shop, user } from './pack';
import { call, expect, open, test, type World } from './world';

const agyFile = (world: World) => join(user(world), '.gemini/config/mcp_config.json');
const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');
const CODEX_EXEC_FLAG = '-c \'mcp_servers.owo-git-agent.tools.request_git.approval_mode="approve"\'';

function prepareAntigravity(world: World, more: object = {}, extraAgents: string[] = []) {
  prepare(world, ['.gemini/config', ...extraAgents], more);
}

async function openMcp(page: import('@playwright/test').Page) {
  const gear = page.locator('[data-tour="settings"]:visible');
  if (!(await gear.count())) await page.locator('button:has(.lucide-panel-left, .lucide-menu):visible').first().click();
  await gear.first().click();
  await page.getByRole('tab', { name: 'MCP' }).click();
}

test('MCP settings manage this program own server and connect Antigravity', async ({ page, world }) => {
  prepareAntigravity(world, { offer_skill_pack: false });
  const before = '{\r\n  "mcpServers": {\r\n    "other": { "command": "node", "args": ["a.js"] }\r\n  },\r\n  "keep": 1.50\r\n}';
  writeFileSync(agyFile(world), before);
  await open(page, world, [shop(world)]);
  await openMcp(page);

  await expect(page.getByRole('heading', { name: "This program's own server" })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'External MCP servers (used by this program)' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Open “AI services”' })).toBeVisible();
  await expect(page.getByText('owo-git-agent mcp')).toBeVisible();

  await page.getByText('15 tools provided').click();
  const toolList = page.getByRole('list', { name: '15 tools provided' });
  await expect(toolList.getByRole('listitem')).toHaveCount(15);
  await expect(toolList.getByText('Read-only')).toHaveCount(13);
  await expect(toolList.getByText('Needs your consent')).toHaveCount(2);
  await expect(toolList.getByText('talks', { exact: true })).toBeVisible();
  await expect(toolList.getByText('talk', { exact: true })).toBeVisible();
  for (const id of ['ask_talk', 'request_git']) {
    const tool = toolList.getByRole('listitem').filter({ has: page.getByText(id, { exact: true }) });
    await expect(tool).toContainText('Needs your consent');
  }

  // Connect and disconnect Antigravity without altering anything else in mcp_config.json.
  const agents = page.getByRole('region', { name: 'Agents that may use this program' });
  await expect(agents.getByRole('listitem')).toHaveCount(1);
  await expect(agents).toContainText('mcp(owo-git-agent/*)');
  const toggle = agents.getByRole('switch', { name: 'Let Antigravity use this program' });
  await toggle.click();
  await expect(toggle).toBeChecked();

  const written = readFileSync(agyFile(world), 'utf8');
  expect(written).toContain('"other": { "command": "node", "args": ["a.js"] }');
  expect(JSON.parse(written).mcpServers['owo-git-agent']).toEqual({
    command: expect.any(String),
    args: ['mcp'],
    timeoutSeconds: 1800,
  });

  await toggle.click();
  await expect(toggle).not.toBeChecked();
  expect(readFileSync(agyFile(world), 'utf8')).toBe(before);

  // Unreadable config stays untouched and surfaces an error.
  const broken = '{ // not valid JSON';
  writeFileSync(agyFile(world), broken);
  await toggle.click();
  await expect(page.getByText('The settings of the agent could not be read. They were left unchanged.')).toBeVisible();
  expect(readFileSync(agyFile(world), 'utf8')).toBe(broken);
});

for (const [language, theme, width] of [
  ['en', 'light', 1360],
  ['zh-CN', 'dark', 860],
  ['de', 'light', 640],
] as const) {
  const name = `${language}-${theme}-${width}`;
  test(`MCP own server section looks right: ${name}`, async ({ page, world, ui }) => {
    prepareAntigravity(world, { language, theme, offer_skill_pack: false });
    await callLikeAntigravity(world);
    await page.setViewportSize({ width, height: 860 });
    await open(page, world, [shop(world)]);
    await openMcp(page);
    await settled(page);
    await check(page, `${ui}-mcp-own-${name}-closed`);
    await page.locator('summary').first().click();
    await settled(page);
    await check(page, `${ui}-mcp-own-${name}-open`);
  });
}

async function callLikeAntigravity(world: World) {
  mkdirSync(join(user(world), '.gemini/config'), { recursive: true });
  writeFileSync(
    agyFile(world),
    JSON.stringify({ mcpServers: { 'owo-git-agent': { command: '/opt/owo', args: ['mcp'], timeoutSeconds: 1800 } } }, null, 2),
  );
}

test('project skill pack leaves Antigravity out and says it needs all projects', async ({ page, world, ui }) => {
  prepareAntigravity(world, {}, ['.codex']);
  await open(page, world, [shop(world)]);

  const dialog = question(page);
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole('radio', { name: 'Only for shop' })).toBeChecked();
  const projectBox = dialog.getByRole('checkbox', { name: /^Codex/ });
  await expect(projectBox).toBeVisible();
  // The tools are for all projects anyway, so only the skill leaves it out.
  await expect(dialog.getByRole('group', { name: 'For which agents?' }).getByRole('checkbox', { name: /Antigravity/ })).toHaveCount(0);
  await expect(dialog.getByRole('group', { name: 'Let them use this program, too?' }).getByRole('checkbox', { name: 'Antigravity' })).not.toBeChecked();
  await expect(dialog).toContainText('Antigravity only sees the skill pack when it is installed for all projects.');
  await check(page, `${ui}-pack-antigravity-project`);

  await dialog.getByRole('radio', { name: 'For all projects on this computer' }).check();
  await expect(dialog.getByRole('checkbox', { name: /^Codex, Antigravity/ })).toBeVisible();
  await expect(dialog).not.toContainText('Antigravity only sees the skill pack when it is installed for all projects.');

  await dialog.getByRole('button', { name: 'Not here' }).click();
  await expect(dialog).toBeHidden();

  await settings(page);
  await page.getByRole('combobox', { name: 'Show skills for' }).selectOption('shop');
  const places = page.getByRole('list', { name: 'Skill pack of OwO! Git Agent' });
  await expect(places).toContainText('Codex');
  await expect(places).not.toContainText('Antigravity');
  await expect(page.getByText('Antigravity only sees the skill pack when it is installed for all projects.')).toBeVisible();

  const { projects } = await call(page, 'GET', '/projects');
  expect((await call(page, 'GET', `/skill-pack?project=${projects[0].id}`)).project).toMatchObject([
    { folder: '.agents/skills', agents: ['Codex'] },
  ]);
});

test('MCP settings explain the optional codex exec flag without writing it', async ({ page, world }) => {
  prepare(world, ['.codex'], { offer_skill_pack: false });
  world.env.OWO_GIT_AGENT_CODEX = join(AGENTS, 'codex');
  await open(page, world, [shop(world)]);
  await openMcp(page);

  const agents = page.getByRole('region', { name: 'Agents that may use this program' });
  await expect(agents).toContainText('Codex');
  const toggle = agents.getByText('Using request_git with codex exec');
  await expect(toggle).toBeVisible();
  await expect(agents.getByText(CODEX_EXEC_FLAG)).toBeHidden();
  await toggle.click();
  await expect(agents).toContainText('codex exec cannot confirm and cancels request_git; with this flag, you still approve each Git command in this app.');
  await expect(agents.getByText(CODEX_EXEC_FLAG)).toBeVisible();
  await expect(agents.getByRole('button', { name: 'Copy codex exec flag' })).toBeVisible();
});
