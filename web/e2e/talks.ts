import { mkdirSync, realpathSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Repo, World } from './world';

interface Talk {
  title?: string;
  request: string;
  /** Without it, the agent is still working. */
  reply?: string;
  /** Tasks and whether they are done. */
  steps?: Record<string, boolean>;
  day?: string;
}

/** Leaves a conversation where Claude Code would. */
export function talk(world: World, repo: Repo, id: string, { title, request, reply, steps, day = '2026-12-10' }: Talk) {
  const cwd = realpathSync(repo.path);
  const folder = join(world.folder, 'home/agents/claude/projects', cwd.replace(/[^a-zA-Z0-9]/g, '-'));
  const message = (type: string, hour: number, message: object) => ({
    parentUuid: null,
    type,
    timestamp: `${day}T${hour}:00:00.000Z`,
    cwd,
    message,
  });
  const todos = Object.entries(steps ?? {}).map(([content, done]) => ({ content, status: done ? 'completed' : 'pending' }));
  const lines: object[] = [message('user', 10, { content: request })];
  if (steps) {
    const content = [{ type: 'tool_use', name: 'TodoWrite', input: { todos } }];
    lines.push(message('assistant', 11, { content, stop_reason: 'tool_use' }));
  }
  if (reply) {
    lines.push(message('assistant', 12, { content: [{ type: 'text', text: reply }], stop_reason: 'end_turn' }));
  }
  if (title) lines.push({ type: 'custom-title', customTitle: title });
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, `${id}.jsonl`), lines.map((line) => `${JSON.stringify(line)}\n`).join(''));
}
