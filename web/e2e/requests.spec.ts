import type { Page } from '@playwright/test';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { connect, stopAgents } from './agents';
import { check, colourOf, settled } from './checks';
import { widths } from './phones';
import { needs } from './workshop';
import { call, expect, open, openView, test, type Repo, type World } from './world';

test.afterEach(stopAgents);

const COMMIT = ['commit', '-m', 'fix: price'];

/** A project with one staged change. */
async function begin(page: Page, world: World) {
  const repo = world.repo('shop');
  repo.write('a.txt', 'a\n');
  repo.commit('feat: start');
  repo.write('a.txt', 'b\n');
  repo.git('add', 'a.txt');
  await open(page, world, [repo]);
  const { projects } = await call(page, 'GET', '/projects');
  await call(page, 'PUT', `/projects/${projects[0].id}`, { ...projects[0], ai_policy: 'allow' });
  return repo;
}

async function claude(page: Page, world: World, repo: Repo) {
  const agent = connect(page, world, repo.path);
  await agent.introduce({ name: 'claude-code', version: '2.1.0' });
  return { ...agent, asks: (args: string[]) => agent.use('request_git', { arguments: { args } }) };
}

const window = (page: Page) => page.getByRole('dialog', { name: /^Claude Code wants to: / });
const no = (page: Page) => window(page).getByRole('button', { name: 'No', exact: true });
const agree = (page: Page) => window(page).getByRole('button', { name: /^Agree/ });
const notice = (page: Page) => page.locator('.visit-notice');
const log = (repo: Repo) => repo.git('log', '--format=%s').trim();

test('the user sees what an agent wants, and this program does it', async ({ page, world }) => {
  const repo = await begin(page, world);
  const agent = await claude(page, world, repo);
  expect((await agent.tools()).map((tool) => tool.name)).toContain('request_git');
  const told = agent.asks(COMMIT);
  await expect(window(page)).toBeVisible();
  await expect(window(page)).toContainText("git commit -m 'fix: price'");
  const command = window(page).locator('.request__command');
  await expect(command.locator('.code-title')).toHaveText(['git', 'commit']);
  await expect(command.locator('.code-string')).toHaveText("'fix: price'");
  await expect(window(page)).toContainText('shop');
  await expect(window(page)).toContainText('Waits for');
  // Return and a click that was already on its way must not agree to anything.
  await expect(no(page)).toBeFocused();
  await expect(agree(page)).toBeEnabled();

  // Closing it decides nothing. The agent goes on waiting, and looks at something else.
  await page.keyboard.press('Escape');
  await expect(window(page)).toBeHidden();
  expect((await agent.use('project_status')).failed).toBe(false);
  expect(log(repo)).toBe('feat: start');
  await expect(notice(page)).toContainText('Waiting for you');
  await notice(page).click();
  await expect(window(page)).toBeVisible();
  await agree(page).click();
  const { text, failed } = await told;
  expect(failed).toBe(false);
  expect(text).toMatch(/^Done\. The user agreed\./);
  expect(log(repo)).toBe('fix: price\nfeat: start');
  await expect(window(page)).toBeHidden();
  await expect(page.getByText('Done in shop: Commit')).toBeVisible();
  // The rest of the page knows about it.
  await expect(page.getByText('Nothing to commit')).toBeVisible();
});

test('a command that waits is also named at the desks, and opened from there', async ({ page, world }) => {
  const repo = await begin(page, world);
  const agent = await claude(page, world, repo);
  const told = agent.asks(COMMIT);
  await expect(window(page)).toBeVisible();
  await page.keyboard.press('Escape');
  await openView(page, 'Board');
  await page.getByRole('button', { name: 'Desks', exact: true }).click();
  const row = needs(page).getByRole('listitem').filter({ hasText: 'Claude Code wants to: Commit' });
  await expect(row).toBeVisible();
  await row.getByRole('button').click();
  await no(page).click();
  await told;
  expect(log(repo)).toBe('feat: start');
  await expect(row).toHaveCount(0);
});

test('a refusal says why, and "do not ask again" lasts until it is taken back', async ({ page, world }) => {
  const repo = await begin(page, world);
  const agent = await claude(page, world, repo);
  const first = agent.asks(COMMIT);
  await window(page).getByRole('textbox', { name: 'Why not' }).fill('Say which price');
  await no(page).click();
  expect((await first).text).toContain('They wrote: "Say which price"');
  await expect(window(page)).toBeHidden();

  const second = agent.asks(['commit', '-m', 'fix: price of tea']);
  await window(page).getByRole('button', { name: 'No, and don’t ask again' }).click();
  expect((await second).text).toContain('do not want to be asked again');
  await expect(page.getByText('Claude Code may not ask in shop any more')).toBeVisible();
  // Another way to the same thing. Nobody is asked.
  const third = await agent.asks(['stash', 'push']);
  expect(third).toMatchObject({ failed: true });
  expect(third.text).toContain('does not want this agent to ask');
  await expect(page.locator('dialog[open]')).toHaveCount(0);

  await expect(notice(page)).toBeVisible({ timeout: 10_000 });
  await notice(page).click();
  const list = page.getByRole('dialog', { name: 'Agents that use this program' });
  await expect(list).toContainText('You stopped it in shop');
  await list.locator('.visits__groups summary').first().click();
  await expect(list.getByText('You said no').first()).toBeVisible();
  await list.getByRole('button', { name: 'Let Claude Code ask again in shop' }).click();
  await expect(list).not.toContainText('You stopped it in shop');
  await page.keyboard.press('Escape');
  const fourth = agent.asks(COMMIT);
  await no(page).click();
  expect((await fourth).failed).toBe(false);
  expect(log(repo)).toBe('feat: start');
});

test('asks again if the project changed, and goes when the agent goes', async ({ page, world }) => {
  const repo = await begin(page, world);
  const agent = await claude(page, world, repo);
  const told = agent.asks(COMMIT);
  await expect(agree(page)).toBeEnabled();
  repo.write('more.txt', 'x\n');
  repo.git('add', 'more.txt');
  await agree(page).click();
  await expect(window(page)).toContainText('The project has just changed.');
  // What it takes along is in the picture from before.
  await window(page).getByText('Before', { exact: true }).click();
  await expect(window(page)).toContainText('more.txt');
  expect(log(repo)).toBe('feat: start');
  await agree(page).click();
  expect((await told).text).toMatch(/^Done\./);

  // Before that, it would be the window of the first one.
  await expect(window(page)).toBeHidden();
  repo.write('a.txt', 'c\n');
  void agent.asks(['commit', '-a', '-m', 'feat: later']);
  await expect(window(page)).toBeVisible();
  agent.giveUp();
  await expect(window(page)).toBeHidden({ timeout: 10_000 });
  await expect(page.getByText('The agent no longer waits, so nothing was done in shop: Commit')).toBeVisible();
  // The whole agent ends.
  void agent.asks(['commit', '-a', '-m', 'feat: later']);
  await expect(window(page)).toBeVisible();
  agent.quit();
  await expect(window(page)).toBeHidden({ timeout: 10_000 });
  expect(log(repo)).toBe('fix: price\nfeat: start');
});

test('only the first of two windows decides, and the other one says so', async ({ page, world, context }) => {
  const repo = await begin(page, world);
  const other = await context.newPage();
  await other.goto(page.url());
  const agent = await claude(page, world, repo);
  const told = agent.asks(COMMIT);
  await expect(agree(page)).toBeEnabled();
  await expect(agree(other)).toBeEnabled();
  // It has not heard of the answer yet.
  await other.route('**/agents/requests', () => undefined);
  await agree(page).click();
  expect((await told).text).toMatch(/^Done\./);
  await agree(other).click();
  await expect(other.getByText('agreed to and carried out in another window')).toBeVisible();
  expect(log(repo)).toBe('fix: price\nfeat: start');
});

test('Codex gets the time the user needs', async ({ page, world }) => {
  world.env.OWO_GIT_AGENT_CODEX = join(import.meta.dirname, '../../crates/engine/tests/agents/codex');
  const file = join(world.folder, 'home/agents/codex/config.toml');
  mkdirSync(join(file, '..'), { recursive: true });
  const before = 'model = "x"\n\n[mcp_servers.owo-git-agent]\ncommand = "/old"\n';
  writeFileSync(file, before);
  await begin(page, world);
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('tab', { name: 'Skills' }).click();
  const list = page.getByRole('region', { name: 'Agents that may use this program' });
  await expect(list).toContainText('It gives you only 50 seconds to answer.');
  // Nothing is changed by itself.
  expect(readFileSync(file, 'utf8')).toBe(before);
  await list.getByRole('button', { name: 'Make it 10 minutes' }).click();
  await expect(list).not.toContainText('seconds to answer');
  expect(readFileSync(file, 'utf8')).toBe(`${before}tool_timeout_sec = 600\n`);
});

for (const [language, theme] of [
  ['en', 'light'],
  ['zh-CN', 'dark'],
  ['de', 'light'],
  ['de', 'dark'],
] as const) {
  test(`looks right at every width: ${language} ${theme}`, async ({ page, world, ui }) => {
    // Several windows at two or three widths, and all of each is checked. On a busy computer that takes a minute.
    test.slow();
    const settings = join(world.folder, 'home/settings.json');
    const saved = JSON.parse(readFileSync(settings, 'utf8'));
    writeFileSync(settings, JSON.stringify({ ...saved, content: { ...saved.content, language, theme } }));
    const repo = await begin(page, world);
    const agent = await claude(page, world, repo);
    const dialog = page.locator('dialog[open]');
    const buttons = dialog.locator('button');
    const shots = async (name: string) => {
      for (const width of widths([1360, 860, 320])) {
        await page.setViewportSize({ width, height: 860 });
        await settled(page);
        await check(page, `${ui}-request-${language}-${theme}-${width}-${name}`);
      }
      await page.setViewportSize({ width: 1360, height: 860 });
    };
    const commit = agent.asks(['commit', '-m', 'fix: a subject that is much longer than the window of a phone is wide, and more']);
    await expect(dialog).toBeVisible();
    await expect(dialog.getByRole('button', { disabled: true })).toHaveCount(0);
    await shots('commit');
    await call(page, 'PUT', '/agents/visits', { paused: true });
    await commit;
    await expect(dialog).toHaveCount(0);
    await call(page, 'PUT', '/agents/visits', { paused: false });
    void agent.asks(['reset', '--hard', 'HEAD']);
    await expect(dialog).toBeVisible();
    await expect(dialog.getByRole('button', { disabled: true })).toHaveCount(0);
    await shots('reset');
    agent.giveUp();
    await expect(dialog).toHaveCount(0);
    repo.git('remote', 'add', 'origin', join(world.folder, 'nowhere.git'));
    void agent.asks(['push', '--force-with-lease', 'origin', 'main']);
    await expect(dialog).toBeVisible();
    await expect(dialog.getByRole('button', { disabled: true })).toHaveCount(0);
    await expect.poll(() => colourOf(buttons.last())).toBe('red');
    await shots('push');
    // Decided for good, so the list has something to say about it.
    await dialog.locator('.dialog__foot button, footer button, button').filter({ hasText: /again|再问|mehr fragen/ }).click();
    await expect(dialog).toHaveCount(0);
    await agent.use('project_status');
    // The narrow window has closed the list of projects, and it stays closed.
    const opener = page.locator('.side-toggle');
    if (await opener.isVisible() && !(await notice(page).isVisible())) await opener.click();
    await expect(notice(page)).toBeVisible({ timeout: 10_000 });
    await notice(page).click();
    await expect(dialog.getByRole('listitem').first()).toBeVisible();
    await shots('list');
  });
}
