import { join } from 'node:path';
import { check } from './checks';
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
    const parts = page.locator('.new-task__parts > div');
    await expect(parts).toHaveCount(2);
    const [first, second] = [await parts.first().boundingBox(), await parts.last().boundingBox()];
    expect(second!.y === first!.y ? 2 : 1).toBe(columns);
    await expect(page.locator('.new-task__parts h2')).toHaveCount(4);
    await page.locator('.new-task').getByRole('checkbox').last().check();
    await check(page, `${ui}-task-parts-${language}-${width}-${theme}`);
  }
});
