import { join } from 'node:path';
import { check, settled } from './checks';
import { mayPush, panel, permit, runCheck, shut, workIn } from './taskBox';
import { expect, open, openView, speak, test } from './world';

const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');

// One test for each, so that they can run beside each other.
for (const [language, tab, theme, width] of [
  ['en', 'Tasks', 'light', 1360],
  ['zh-CN', '任务', 'light', 1360],
  ['zh-CN', '任务', 'dark', 1360],
  ['de', 'Aufgaben', 'light', 860],
  ['de', 'Aufgaben', 'dark', 1360],
  ['zh-CN', '任务', 'light', 860],
] as const) {
  test(`a new task is one box, and its panels stay in the window: ${language}, ${theme}, ${width}px`, async ({ page, world, ui }) => {
    const repo = world.repo('shop');
    repo.write('greeting.ts', "export const greeting = 'Hi';\n");
    repo.commit('feat: start');
    world.env.OWO_GIT_AGENT_CLAUDE = join(AGENTS, 'claude');
    world.env.OWO_GIT_AGENT_CODEX = join(AGENTS, 'codex');
    await open(page, world, [repo]);
    await page.setViewportSize({ width, height: width === 860 ? 720 : 860 });
    await page.emulateMedia({ colorScheme: theme });
    await speak(page, language);
    await openView(page, tab);
    await expect(page.locator('.new-task')).toBeVisible();
    if (ui === 'glass' && width === 860) {
      const nav = (await page.locator('header.top').boundingBox())!;
      const heading = (await page.locator('.new-task h2').boundingBox())!;
      expect(heading.y - (nav.y + nav.height)).toBeGreaterThanOrEqual(16);
    }
    await check(page, `${ui}-task-box-${language}-${width}-${theme}`);
    const chips = page.locator('.new-task .chip');
    await expect(chips).toHaveCount(4);
    for (let at = 0; at < 4; at++) {
      await chips.nth(at).click();
      const opened = page.locator('.drop-panel:not([data-leaving])');
      await expect(opened).toHaveCount(1);
      await settled(page);
      const box = (await opened.boundingBox())!;
      const size = page.viewportSize()!;
      expect(box.x).toBeGreaterThanOrEqual(0);
      expect(box.y).toBeGreaterThanOrEqual(0);
      expect(box.x + box.width).toBeLessThanOrEqual(size.width);
      expect(box.y + box.height).toBeLessThanOrEqual(size.height);
      await check(page, `${ui}-task-panel-${at + 1}-${language}-${width}-${theme}`);
      // Escape closes only the panel, and the focus is where it was.
      await page.keyboard.press('Escape');
      await expect(opened).toHaveCount(0);
      await expect(chips.nth(at)).toBeFocused();
    }
  });
}

test('a panel closes when something else is pressed, and Enter in it sends nothing', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('notes.txt', 'hello');
  repo.commit('feat: start');
  world.env.OWO_GIT_AGENT_CODEX = join(AGENTS, 'codex');
  await open(page, world, [repo]);
  await openView(page, 'Tasks');
  const words = page.getByRole('textbox', { name: 'What should be done?' });
  await words.fill('plan');
  const after = await panel(page, 'Afterwards');
  await after.getByRole('switch', { name: 'Run a check' }).check();
  await after.getByRole('textbox', { name: /^Command/ }).fill('true');
  await page.keyboard.press('Enter');
  await expect(after).toHaveCount(0);
  await expect(words).toHaveValue('plan');
  const may = await panel(page, 'Permissions');
  await words.click();
  await expect(may).toHaveCount(0);
  // Shift and Enter begin a new line, Enter alone starts the task.
  await words.press('Shift+Enter');
  await expect(words).toHaveValue('plan\n');
});

test('a plan releases writing and pushing, including after switching back', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('notes.txt', 'hello');
  repo.commit('feat: start');
  world.env.OWO_GIT_AGENT_CODEX = join(AGENTS, 'codex');
  await open(page, world, [repo]);
  await openView(page, 'Tasks');
  const start = page.getByRole('button', { name: 'Start task' });
  await expect(start).toBeDisabled();
  await page.getByRole('textbox', { name: 'What should be done?' }).fill('plan');
  await workIn(page, 'Work in a separate folder');
  await mayPush(page);
  await runCheck(page);
  await expect(start).toBeDisabled();
  await permit(page, 'Plan');
  for (const name of [/^Where it works: /, /^Afterwards: /]) await expect(page.getByRole('button', { name })).toHaveCount(0);
  const plan = await panel(page, 'Permissions');
  await expect(plan.getByRole('switch', { name: 'May push' })).toHaveCount(0);
  await shut(page, plan);
  await expect(start).toBeEnabled();
  await permit(page, 'Automatic');
  await expect(page.getByRole('button', { name: 'Where it works: Work in my folder' })).toBeVisible();
  const may = await panel(page, 'Permissions');
  await expect(may.getByRole('switch', { name: 'May push' })).not.toBeChecked();
  await shut(page, may);
  await expect(page.getByRole('button', { name: 'Afterwards: The check needs a command' })).toBeVisible();
  await expect(start).toBeDisabled();
});

test('choosing a model of the other agent keeps the list and the focus', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('notes.txt', 'hello');
  repo.commit('feat: start');
  world.env.OWO_GIT_AGENT_CLAUDE = join(AGENTS, 'claude');
  world.env.OWO_GIT_AGENT_CODEX = join(AGENTS, 'codex');
  await open(page, world, [repo]);
  await openView(page, 'Tasks');
  const who = await panel(page, 'Who does it');
  const other = who.getByRole('group', { name: 'Models of Codex' }).getByRole('button');
  await expect.poll(() => other.count()).toBeGreaterThan(2);
  const names = await other.allTextContents();
  const asked: string[] = [];
  page.on('request', (request) => {
    if (/\/agents\/\w+\/models/.test(request.url())) asked.push(request.url());
  });
  await other.nth(1).click();
  await expect(other.nth(1)).toHaveAttribute('aria-pressed', 'true');
  expect(await other.allTextContents()).toEqual(names);
  await expect(other.nth(1)).toBeFocused();
  expect(asked).toEqual([]);
  await shut(page, who);
  await expect(page.getByRole('button', { name: /^Who does it: Codex/ })).toBeFocused();
});
