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
    ['de', 'Aufgaben', 'dark', 1360, 1],
    ['zh-CN', '任务', 'light', 860, 1],
  ] as const) {
    await page.setViewportSize({ width, height: 1000 });
    await page.emulateMedia({ colorScheme: theme });
    await speak(page, language);
    await openView(page, tab);
    // One side at a time where there is little room.
    await expect(page.locator('.new-task').or(page.getByRole('button', { name: '新任务' })).first()).toBeVisible();
    if (!(await page.locator('.new-task').isVisible())) await page.getByRole('button', { name: '新任务' }).click();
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
    await check(page, `${ui}-task-parts-${language}-${width}-${theme}`);
  }
});
