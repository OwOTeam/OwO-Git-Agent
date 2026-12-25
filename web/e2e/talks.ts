import { mkdirSync, realpathSync, utimesSync, writeFileSync } from 'node:fs';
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
  model?: string;
  /** The service refused to answer. */
  refused?: 'rate_limit' | 'authentication_failed';
  /** Nothing was written to the file for a day. */
  rested?: boolean;
}

/** Leaves a conversation where Claude Code would. */
export function talk(world: World, repo: Repo, id: string, said: Talk) {
  const { title, request, reply, steps, day = '2026-12-10', model, refused, rested } = said;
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
    // A copy keeps the ids of its messages.
    const id = `msg_${reply}`;
    lines.push(message('assistant', 12, { id, model, content: [{ type: 'text', text: reply }], stop_reason: 'end_turn' }));
  }
  if (refused) {
    const content = [{ type: 'text', text: 'No answer this time' }];
    lines.push({ ...message('assistant', 13, { model: '<synthetic>', content }), isApiErrorMessage: true, error: refused });
  }
  if (title) lines.push({ type: 'custom-title', customTitle: title });
  mkdirSync(folder, { recursive: true });
  const file = join(folder, `${id}.jsonl`);
  writeFileSync(file, lines.map((line) => `${JSON.stringify(line)}\n`).join(''));
  if (rested) utimesSync(file, Date.now() / 1000 - 86_400, Date.now() / 1000 - 86_400);
  return file;
}

/** Leaves a conversation where Codex would. It has no title of its own. */
export function codexTalk(world: World, repo: Repo, id: string, said: Pick<Talk, 'request' | 'reply' | 'day' | 'model'>) {
  const { request, reply, day = '2026-12-10', model } = said;
  const cwd = realpathSync(repo.path);
  const event = (type: string, payload: object) => ({ timestamp: `${day}T10:00:00Z`, type, payload });
  const message = (role: string, text: string) => event('response_item', { type: 'message', role, content: [{ type: 'input_text', text }] });
  const lines = [
    event('session_meta', { id, cwd }),
    ...(model ? [event('turn_context', { cwd, model })] : []),
    message('user', request),
    ...(reply ? [message('assistant', reply), event('event_msg', { type: 'task_complete' })] : []),
  ];
  const folder = join(world.folder, 'home/agents/codex/sessions', ...day.split('-'));
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, `rollout-${id}.jsonl`), lines.map((line) => `${JSON.stringify(line)}\n`).join(''));
}
