import { createElement, type ReactNode } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, test, vi } from 'vitest';
import type { CommandDisplay, Task } from '../src/api/taskTypes';
import { TaskCommand, TaskOutput } from '../src/features/tasks/TaskCommand';
import { LanguageProvider } from '../src/i18n';
import { taskCommandDetails } from '../src/logic/taskCommands';

vi.mock('../src/parts/kit', () => ({
  useKit: () => ({
    names: { raw: 'raw', muted: 'muted' },
    Disclose: ({ summary, children }: { summary: string; children: ReactNode }) =>
      createElement('details', null, createElement('summary', null, summary), children),
  }),
}));

const draw = (child: ReactNode) =>
  renderToStaticMarkup(createElement(LanguageProvider, { language: 'en', children: child }));

const display: CommandDisplay = {
  shell: 'PowerShell',
  launcher: 'pwsh -NoProfile -ExecutionPolicy Bypass -Command',
  script: "  Write-Output '命令 🙂'\n  Write-Output '<sample>'",
};

test('a command and its approval are looked up by step, with or without extra detail', () => {
  const task = {
    steps: [
      { kind: 'tool', id: 'a', name: 'command', about: 'raw tool', outcome: 'failed' },
      { kind: 'request', id: 'a', name: 'command', about: 'raw question', allowed: false, unanswered: false },
      { kind: 'tool', id: 'b', name: 'Bash', about: 'pwd', outcome: 'done' },
    ],
    command_displays: { 1: display },
    command_outputs: { 0: { text: 'File missing' } },
  } satisfies Pick<Task, 'steps' | 'command_displays' | 'command_outputs'>;
  expect(taskCommandDetails(task, 0)).toEqual({ output: { text: 'File missing' } });
  expect(taskCommandDetails(task, 1)).toEqual({ display });
  expect(taskCommandDetails(task, 2)).toEqual({});
  expect(taskCommandDetails({ steps: task.steps }, 0)).toEqual({});
});

test('renders the shell, all launcher options and the script as text', () => {
  const markup = draw(createElement(TaskCommand, { text: 'Legacy wrapper', display }));
  expect(markup).toContain('>PowerShell<');
  expect(markup).toContain(display.launcher);
  expect(markup).toContain('  <span');
  expect(markup).toContain('命令 🙂');
  expect(markup).toContain('&lt;sample&gt;');
  expect(markup).not.toContain('Legacy wrapper');
  expect(draw(createElement(TaskCommand, { text: 'Legacy wrapper' }))).toContain('Legacy');
});

test('offers command diagnostics through a disclosure with a distinct error-output label', () => {
  const output = 'Missing <file>\nTry a different name';
  const failed = draw(createElement(TaskOutput, { text: output }));
  expect(failed).toContain('<summary>Show the output</summary>');
  expect(failed).toContain('Missing &lt;file&gt;\nTry a different name');
  expect(draw(createElement(TaskOutput, { text: output, stderr: true }))).toContain('<summary>Show error output</summary>');
});
