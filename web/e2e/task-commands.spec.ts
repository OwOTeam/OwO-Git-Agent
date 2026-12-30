import type { CommandDisplay, Task, TaskSummary } from '../src/api/taskTypes';
import { check } from './checks';
import { call, expect, open, openView, speak, test } from './world';

const displayed: CommandDisplay = {
  shell: 'PowerShell',
  launcher: 'powershell.exe -NoProfile -ExecutionPolicy Bypass -Command',
  script: "  $words -split ' '\nWrite-Output  \"中文🙂\"",
};
// Adjacent single and double quotes as sent by Codex (shlex 1.3.0).
const raw = displayed.launcher + " '  $words -split '" + "\"' '\nWrite-Output  \\\"中文🙂\\\"\"";
const plain = "tool --format 'plain  value'";
const failed = 'File missing: <notes.txt>';
const stderr = 'This command wrote to its error stream.';
const title = 'Read notes';

const looks = [
  { language: 'en', theme: 'dark', width: 1360, tab: 'Tasks', failure: 'failed', output: 'Show the output', error: 'Show error output' },
  { language: 'zh-CN', theme: 'light', width: 1360, tab: '任务', failure: '失败', output: '看输出', error: '查看错误信息' },
  { language: 'de', theme: 'dark', width: 860, tab: 'Aufgaben', failure: 'fehlgeschlagen', output: 'Ausgabe zeigen', error: 'Fehlerausgabe zeigen' },
] as const;

/** Replays the task API contract while keeping the real task views and controls. */
for (const look of looks) {
  test(`task command and diagnostics in ${look.language} (FR-207)`, async ({ page, world, ui }) => {
    test.slow();
    const repo = world.repo('shop');
    repo.write('notes.txt', 'one\n');
    repo.commit('feat: notes');
    await page.emulateMedia({ colorScheme: look.theme });
    await page.setViewportSize({ width: look.width, height: 860 });
    await open(page, world, [repo]);
    const { projects } = await call(page, 'GET', '/projects');
    const summary: TaskSummary = {
      id: 'abcd1234', title, agent: 'codex', state: 'asking', branch: null, updated_at: new Date().toISOString(),
    };
    const task: Task = {
      id: summary.id, title, agent: summary.agent, state: summary.state, updated_at: summary.updated_at,
      created_at: summary.updated_at, permission: 'manual', push: false, model: null, tree: null, conversation: null,
      beginning: { files: 'a', head: null, branch: null },
      steps: [
        { kind: 'tool', id: 'one', name: 'command', about: raw, outcome: 'failed' },
        { kind: 'tool', id: 'two', name: 'command', about: plain, outcome: 'done' },
        { kind: 'request', id: 'three', name: 'command', about: raw, allowed: null, unanswered: false },
      ],
      command_displays: { 0: displayed, 2: displayed },
      command_outputs: { 0: { text: failed }, 1: { text: stderr, stderr: true } },
      tokens: { input: 0, cached: 0, cache_write: 0, output: 0 }, check: null, tries: 0,
    };
    const base = `**/api/v1/projects/${projects[0].id}/tasks`;
    await page.route(base, (route) => route.fulfill({ json: [summary] }));
    await page.route(`${base}/${task.id}`, (route) => route.fulfill({ json: task }));
    await page.route(`${base}/${task.id}/changes`, (route) => route.fulfill({ json: { now: 'a', files: [] } }));
    await speak(page, look.language);
    await openView(page, look.tab);
    await page.getByRole('button', { name: /^Read notes/ }).click();

    const course = page.locator('.task__steps');
    const tools = course.locator('.task__step--tool');
    const question = course.getByRole('alert');
    // Whoever decides sees all of it. What is over takes one line.
    await expect(question.getByText('PowerShell', { exact: true })).toBeVisible();
    await expect(question.getByText(displayed.launcher, { exact: true })).toBeVisible();
    expect(await question.locator('.task-command__script').textContent()).toBe(displayed.script);
    const line = tools.first().locator('.task__tool');
    await expect(line.getByText('PowerShell', { exact: true })).toHaveAttribute('title', displayed.launcher);
    await expect(line.locator('code')).toHaveAttribute('title', displayed.script);
    expect(await line.locator('code').textContent()).toBe(displayed.script);
    expect((await line.boundingBox())!.height).toBeLessThan(40);
    await expect(tools.first().getByText(look.failure, { exact: true })).toBeVisible();
    await expect(tools.last().getByText(look.failure, { exact: true })).toHaveCount(0);
    expect(await tools.last().locator('code').textContent()).toBe(plain);
    await expect(question.getByRole('button').first()).toBeVisible();
    const screenshot = `${ui}-task-commands-${look.language}-${look.theme}-${look.width}`;
    await check(page, `${screenshot}-approval`);

    for (const [index, label, output] of [[0, look.output, failed], [1, look.error, stderr]] as const) {
      const step = tools.nth(index);
      const words = step.locator('pre');
      await expect(words).toBeHidden();
      await step.getByText(label, { exact: true }).click();
      await expect(words).toBeVisible();
      expect(await words.textContent()).toBe(output);
    }
    await check(page, `${screenshot}-output`);
  });
}
