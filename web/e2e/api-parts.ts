import { join } from 'node:path';
import type { Client, Method } from './client';
import { expect, type Model } from './world';

export type On = (method: Method, path: string, values?: Record<string, string>, body?: unknown) => ReturnType<Client['call']>;

/** Questions in several rounds, servers with tools, and the account of ChatGPT. */
export async function useHelpers(api: Client, on: On, id: string, model: Model) {
  const line = `python3 '${join(import.meta.dirname, '../../crates/engine/tests/agents/mcp')}' new`;
  const server = { name: 'Weather', reach: { kind: 'program', line }, on: true, allowed: [], secret: 'SECRET_WORD=x' };
  const added = (await api.call('post', '/mcp-servers', {}, server)).data;
  expect((await api.call('post', '/mcp-servers/{server}/test', { server: added.id })).data).toHaveLength(2);
  model.rounds = [
    [{ name: 'find_files', input: {} }, { name: 'mcp_Weather_weather_now', input: { city: 'Rome' } }],
    [{ name: 'propose_git', input: { args: ['tag', 'seen'] } }],
  ];
  const kinds: unknown[] = [];
  const answer = await api.call('post', '/projects/{id}/assist/chat', { id }, { text: 'Look', language: 'en' }, {}, async (line) => {
    kinds.push(line.type);
    if (line.type === 'asks') await api.call('post', '/chat-questions/{question}', { question: String(line.id) }, { consent: 'once' });
  });
  expect(kinds.filter((kind) => kind === 'asks')).toHaveLength(2);
  expect(kinds).toContain('changed');
  expect(answer.data.result.used).toHaveLength(3);
  const late = await api.call('post', '/chat-questions/{question}', { question: 'gone' }, { consent: 'no' });
  expect(late.data.code).toBe('30117_git_outdated_view');
  await on('get', '/chats/{chat}', { chat: answer.data.result.chat.id });
  await api.call('put', '/mcp-servers/{server}', { server: added.id }, { ...server, on: false, secret: null });
  expect((await api.call('get', '/mcp-servers')).data).toMatchObject([{ name: 'Weather', on: false, has_secret: true }]);
  await api.call('delete', '/mcp-servers/{server}', { server: added.id });

  model.reply = 'new';
  const lines = { path: 'greeting.txt', before: 'a\n', text: 'old\n', after: 'b\n', wish: 'Make it new' };
  expect((await on('post', '/assist/rewrite', {}, lines)).data.result.text).toBe('new\n');

  // Nobody is there to sign in with. The browser tests have a stand-in.
  expect((await api.call('post', '/chatgpt/sign-in', {}, {})).data.code).toBe('40207_ai_unreachable');
  await api.call('delete', '/chatgpt/sign-in');
  expect((await api.call('get', '/chatgpt')).data).toMatchObject({ signed_in: false, url: null });
  expect((await api.call('delete', '/chatgpt')).data).toEqual({ everywhere: true });
}

/** A task from its beginning to its end, and what belongs to agents. */
export async function useTasks(api: Client, on: On, id: string) {
  const project = (await api.call('get', '/projects')).data.projects.find((item: { id: string }) => item.id === id);
  await api.call('put', '/projects/{id}', { id }, { ...project, ai_policy: 'allow' });
  const begin = async (text: string) => {
    const body = { agent: 'codex', permission: 'manual', tree: false, push: false, model: null, text, check: { command: 'true', rounds: 0 } };
    return (await on('post', '/tasks', {}, body)).data.id as string;
  };
  const until = async (task: string, state: string) => {
    for (;;) {
      const now = (await on('get', '/tasks/{task}', { task })).data;
      if (now.state === state) return now;
      await new Promise((resolve) => setTimeout(resolve, 50));
    }
  };
  const task = await begin('write a file');
  const asking = await until(task, 'asking');
  const request = asking.steps.at(-1).id;
  await on('post', '/tasks/{task}/answer', { task }, { request, allow: true });
  await until(task, 'ready');
  const changes = await on('get', '/tasks/{task}/changes', { task });
  await on('get', '/tasks/{task}/diff', { task, now: changes.data.now, path: changes.data.files[0].path });
  await on('post', '/tasks/{task}/say', { task }, { text: 'wait for me' });
  await on('post', '/tasks/{task}/stop', { task });
  await until(task, 'stopped');
  await on('post', '/tasks/{task}/discard', { task });
  await on('delete', '/tasks/{task}', { task });
  const second = await begin('make something');
  await until(second, 'ready');
  await on('post', '/tasks/{task}/accept', { task: second }, {});
  await on('get', '/tasks');
  await api.call('get', '/plans', { refresh: 'true' });
  await api.call('put', '/plans/{agent}', { agent: 'codex' }, { watched: true, threshold: 10 });
  await api.call('get', '/agents/tools');
  await api.call('put', '/agents/{agent}/tools', { agent: 'codex' });
  await api.call('delete', '/agents/{agent}/tools', { agent: 'codex' });
  const usage = await api.call('get', '/usage', { days: '7', offset: '0', agents: 'true' });
  await api.call('get', '/usage/day', { day: usage.data.to, offset: '0', agents: 'true' });
  const tools = await api.call('post', '/mcp', {}, { jsonrpc: '2.0', id: 1, method: 'tools/list' });
  expect(tools.data.result.tools.length).toBeGreaterThan(3);
  // Only the agent of a running task may ask, and this is the token of the page.
  const wish = { args: ['commit'], folder: '/', input: '', editor: false };
  expect((await api.call('post', '/git-wishes', {}, wish)).data).toMatchObject({ code: '10001_signed_out' });
}

/** The skill that comes with the program, for one project and for all. */
export async function useSkillPack(api: Client, project: string) {
  const folders = ['.claude/skills'];
  const pack = await api.call('get', '/skill-pack', { project });
  expect(pack.data.project).toMatchObject([{ folder: '.claude/skills', state: 'missing', linked: false }]);
  await api.call('post', '/skill-pack/check', { project });
  await api.call('put', '/skill-pack', { project }, { folders });
  await api.call('put', '/skill-pack', {}, { folders });
  expect((await api.call('get', '/skill-pack', { project })).data.user[0]).toMatchObject({ state: 'current', linked: true });
  await api.call('post', '/skill-pack/remove', {}, { folders });
  await api.call('post', '/skill-pack/remove', { project }, { folders });
}
