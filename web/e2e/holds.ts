import { spawn } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { agentsOf } from './atWork';
import { call, open, test, type Repo, type World } from './world';

const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');
export const settingsOf = (world: World) => join(agentsOf(world), 'settings.json');
export const COMMIT = "git add -A && git commit -m 'fix: price'";

/** Everything that still waits when a test ends. */
let waiting: (() => void)[] = [];

/** Before a test. */
export function withHooks(world: World) {
  // Hooks go through a shell that Windows does not have.
  test.skip(process.platform === 'win32');
  world.env.OWO_GIT_AGENT_CLAUDE = join(AGENTS, 'claude');
  world.env.OWO_GIT_AGENT_CODEX = join(AGENTS, 'codex');
}

/** After a test. */
export function stopAll() {
  for (const stop of waiting) stop();
  waiting = [];
}

/** Runs the hook exactly as Claude Code finds it in its settings, and waits for its word. */
export function runs(world: World, repo: Repo, line: string) {
  const { hooks } = JSON.parse(readFileSync(settingsOf(world), 'utf8'));
  const entry = hooks.PreToolUse.find((group: { matcher?: string }) => group.matcher);
  const message = { hook_event_name: 'PreToolUse', session_id: 'typo', cwd: repo.path, tool_name: 'Bash', tool_use_id: 't1', tool_input: { command: line } };
  const env = { ...process.env, OWO_GIT_AGENT_HOME: join(world.folder, 'home'), OWO_GIT_AGENT_TASK_URL: undefined };
  // A group of its own, which the agent ends as a whole.
  const child = spawn('/bin/sh', ['-c', entry.hooks[0].command], { env, detached: true, stdio: ['pipe', 'pipe', 'ignore'] });
  let said = '';
  child.stdout.on('data', (part) => (said += part));
  child.stdin.end(JSON.stringify(message));
  const told = new Promise<{ decision: string | null; reason?: string }>((resolve, reject) => {
    child.on('close', (code) => {
      if (code !== 0 && code !== null) return reject(new Error(`the hook ended with ${code}`));
      const output = said ? JSON.parse(said).hookSpecificOutput : {};
      resolve({ decision: output.permissionDecision ?? null, reason: output.permissionDecisionReason });
    });
  });
  const stop = () => {
    if (child.exitCode === null && child.signalCode === null) process.kill(-child.pid!, 'SIGKILL');
  };
  waiting.push(stop);
  return { told, stop };
}

/** A project with one change that is not staged. */
export function shop(world: World, name = 'shop') {
  const repo = world.repo(name);
  repo.write('a.txt', 'a\n');
  repo.commit('feat: start');
  repo.write('a.txt', 'b\n');
  return repo;
}

/** The hook is in the settings, and the user wants to be asked in the projects. */
export async function begin(page: Page, world: World, others: Repo[] = []) {
  const repo = shop(world);
  await open(page, world, [repo, ...others]);
  const { projects } = await call(page, 'GET', '/projects');
  await call(page, 'PUT', '/agents/claude/hold', { on: true });
  for (const { id } of projects) await call(page, 'PUT', `/projects/${id}/hold`, { on: true });
  return repo;
}

export const window = (page: Page) => page.getByRole('dialog', { name: /^Claude Code wants to: / });
export const no = (page: Page) => window(page).getByRole('button', { name: 'No', exact: true });
export const agree = (page: Page) => window(page).getByRole('button', { name: /^Agree/ });
