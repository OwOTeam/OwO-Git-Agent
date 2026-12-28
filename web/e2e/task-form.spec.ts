import { join } from 'node:path';
import { check, settled } from './checks';
import { expect, open, openView, speak, test } from './world';

const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');

test('a new task has a part for each question, and uses the room', async ({ page, world, ui }) => {
  const repo = world.repo('shop');
  repo.write('greeting.ts', "export const greeting = 'Hi';\n");
  repo.commit('feat: start');
  world.env.OWO_GIT_AGENT_CLAUDE = join(AGENTS, 'claude');
  world.env.OWO_GIT_AGENT_CODEX = join(AGENTS, 'codex');
  await open(page, world, [repo]);
  for (const [language, tab, theme, width, columns] of [
    ['en', 'Tasks', 'light', 1920, 2],
    ['zh-CN', '任务', 'light', 1920, 2],
    ['zh-CN', '任务', 'dark', 1920, 2],
    ['de', 'Aufgaben', 'light', 1920, 2],
    ['de', 'Aufgaben', 'dark', 1360, 2],
    ['zh-CN', '任务', 'light', 860, 1],
  ] as const) {
    await page.setViewportSize({ width, height: width === 860 ? 720 : 1000 });
    await page.emulateMedia({ colorScheme: theme });
    await speak(page, language);
    await openView(page, tab);
    await expect(page.locator('.new-task')).toBeVisible();
    await expect(page.locator('.new-task__foot button')).toHaveCount(1);
    const parts = page.locator('.new-task__parts section');
    await expect(parts).toHaveCount(4);
    await page.locator('.new-task').getByRole('checkbox').last().check();
    await settled(page);
    const box = async (at: number) => (await parts.nth(at).boundingBox())!;
    const [what, who, may, after] = [await box(0), await box(1), await box(2), await box(3)] as const;
    if (columns === 2) {
      // What stands beside each other begins and ends at the same height.
      for (const [left, right] of [[what, may], [who, after]] as const) {
        expect(Math.abs(left.y - right.y)).toBeLessThanOrEqual(1);
        expect(Math.abs(left.height - right.height)).toBeLessThanOrEqual(1);
      }
    } else expect(may.y).toBeGreaterThan(who.y + who.height);
    const foot = page.locator('.new-task__foot button');
    const before = (await foot.boundingBox())!;
    expect(before.y + before.height).toBeLessThanOrEqual(page.viewportSize()!.height - 16);
    await page.locator('.new-task__parts').evaluate((box) => { box.scrollTop = 0; });
    expect((await foot.boundingBox())!.y).toBeCloseTo(before.y);
    await check(page, `${ui}-task-parts-${language}-${width}-${theme}`);
  }
});

test('a plan releases writing and pushing, including after switching back', async ({ page, world }) => {
  const repo = world.repo('shop');
  repo.write('notes.txt', 'hello');
  repo.commit('feat: start');
  world.env.OWO_GIT_AGENT_CODEX = join(AGENTS, 'codex');
  await open(page, world, [repo]);
  await openView(page, 'Tasks');
  const tree = page.getByRole('checkbox', { name: 'Work in a separate folder' });
  const push = page.getByRole('checkbox', { name: 'May push' });
  const check = page.getByRole('checkbox', { name: 'Run a check' });
  const start = page.getByRole('button', { name: 'Start task' });
  await expect(start).toBeDisabled();
  await page.getByRole('textbox', { name: 'What should be done?' }).fill('plan');
  await tree.check();
  await push.check();
  await check.check();
  await expect(page.getByRole('textbox', { name: 'Command' })).toHaveAttribute('aria-invalid', 'true');
  await expect(start).toBeDisabled();
  const permissions = page.getByRole('group', { name: 'Permissions' });
  await permissions.getByRole('button', { name: 'Plan', exact: true }).click();
  for (const control of [tree, push, check]) await expect(control).toHaveCount(0);
  await expect(start).toBeEnabled();
  await permissions.getByRole('button', { name: 'Automatic' }).click();
  for (const control of [tree, push]) await expect(control).not.toBeChecked();
  await expect(check).toBeChecked();
  await expect(start).toBeDisabled();
});
