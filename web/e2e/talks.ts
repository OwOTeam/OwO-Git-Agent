import { mkdirSync, realpathSync, utimesSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Repo, World } from './world';

interface Talk {
  title?: string;
  request: string;
  /** Without it, the agent is still working. */
  reply?: string;
  /** The conversation that this one is a copy of: both have the same answer. */
  copyOf?: string;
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
  const { title, request, reply, copyOf = id, steps, day = '2026-12-10', model, refused, rested } = said;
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
    // Every answer has an id of its own, whatever it says. Only a copy keeps it.
    lines.push(message('assistant', 12, { id: `msg_${copyOf}`, model, content: [{ type: 'text', text: reply }], stop_reason: 'end_turn' }));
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

/** A request with its answer. The same one in two files is a copy. */
export interface Turn {
  id: string;
  /** Such as `2026-12-02T10`. */
  hour: string;
  request: string;
  /** Empty if nobody answered. */
  reply: string;
}

/** Leaves one file of a conversation that can go on in another one. Nobody touched it for a day. */
export function talkFile(world: World, repo: Repo, id: string, title: string, turns: Turn[]) {
  const cwd = realpathSync(repo.path);
  const lines = turns.flatMap(({ id, hour, request, reply }) => {
    const answer = { id: `msg_${id}`, model: 'claude-opus-5-6', content: [{ type: 'text', text: reply }], stop_reason: 'end_turn' };
    return [
      { parentUuid: null, type: 'user', uuid: id, timestamp: `${hour}:00:00.000Z`, cwd, message: { content: request } },
      ...(reply ? [{ parentUuid: id, type: 'assistant', timestamp: `${hour}:05:00.000Z`, cwd, message: answer }] : []),
    ];
  });
  const folder = join(world.folder, 'home/agents/claude/projects', cwd.replace(/[^a-zA-Z0-9]/g, '-'));
  mkdirSync(folder, { recursive: true });
  const file = join(folder, `${id}.jsonl`);
  writeFileSync(file, [...lines, { type: 'custom-title', customTitle: title }].map((line) => `${JSON.stringify(line)}\n`).join(''));
  const yesterday = Date.now() / 1000 - 86_400;
  utimesSync(file, yesterday, yesterday);
  return file;
}

/** What a conversation of Codex used, and at which speed somebody let it go on. */
export interface CodexUsed {
  output: number;
  speed?: string;
}

/** Leaves a conversation where Codex would. It has no title of its own. */
export function codexTalk(world: World, repo: Repo, id: string, said: Pick<Talk, 'request' | 'reply' | 'day' | 'model'> & { used?: CodexUsed }) {
  const { request, reply, day = '2026-12-10', model, used } = said;
  const cwd = realpathSync(repo.path);
  const event = (type: string, payload: object) => ({ timestamp: `${day}T10:00:00Z`, type, payload });
  const message = (role: string, text: string) => event('response_item', { type: 'message', role, content: [{ type: 'input_text', text }] });
  const count = ({ output }: CodexUsed) => ({ input_tokens: 1000, cached_input_tokens: 0, output_tokens: output });
  const lines = [
    event('session_meta', { id, cwd }),
    ...(model ? [event('turn_context', { cwd, model })] : []),
    ...(used?.speed ? [event('event_msg', { type: 'thread_settings_applied', thread_id: id, thread_settings: { service_tier: used.speed } })] : []),
    message('user', request),
    ...(used ? [event('event_msg', { type: 'token_count', info: { total_token_usage: count(used), last_token_usage: count(used) } })] : []),
    ...(reply ? [message('assistant', reply), event('event_msg', { type: 'task_complete' })] : []),
  ];
  const folder = join(world.folder, 'home/agents/codex/sessions', ...day.split('-'));
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, `rollout-${id}.jsonl`), lines.map((line) => `${JSON.stringify(line)}\n`).join(''));
}

/** An answer with what it used. The same id is the same answer, wherever it stands. */
export interface Answered {
  id: string;
  daysAgo: number;
  output: number;
  model?: string;
  /** What the conversation was held with. */
  entrypoint?: string;
}

/** Leaves what Claude Code writes about its answers, in a folder that need not be a project. */
export function answered(world: World, folder: string, talk: string, answers: Answered[]) {
  const lines = answers.map(({ id, daysAgo, output, model = 'claude-opus-5-6', entrypoint = 'cli' }) => ({
    parentUuid: null,
    type: 'assistant',
    timestamp: new Date(Date.now() - daysAgo * 86_400_000).toISOString(),
    sessionId: talk,
    cwd: folder,
    entrypoint,
    message: {
      id,
      model,
      content: [{ type: 'text', text: 'Nobody keeps these words' }],
      usage: { input_tokens: 1000, cache_read_input_tokens: 9000, cache_creation_input_tokens: 0, output_tokens: output },
    },
  }));
  const place = join(world.folder, 'home/agents/claude/projects', folder.replace(/[^a-zA-Z0-9]/g, '-'));
  mkdirSync(place, { recursive: true });
  writeFileSync(join(place, `${talk}.jsonl`), lines.map((line) => `${JSON.stringify(line)}\n`).join(''));
}

/** A packed record of Codex that nobody can unpack. */
export function damaged(world: World) {
  const folder = join(world.folder, 'home/agents/codex/sessions/2026/12/10');
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, 'rollout-damaged.jsonl.zst'), 'this was never packed');
}
