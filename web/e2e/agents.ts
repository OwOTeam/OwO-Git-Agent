import type { Page } from '@playwright/test';
import { spawn, type ChildProcess } from 'node:child_process';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { PROGRAM, type World } from './world';

const agents: ChildProcess[] = [];

export function stopAgents() {
  for (const agent of agents.splice(0)) agent.kill();
}

export interface Answer {
  text: string;
  failed: boolean;
}

/** Speaks like an agent in a terminal: starts the real command and writes one message per line. */
export function connect(page: Page, world: World, folder: string) {
  const env = { ...process.env, OWO_GIT_AGENT_HOME: join(world.folder, 'home') };
  const { port } = new URL(page.url());
  const program = spawn(PROGRAM, ['mcp', '--port', port], { cwd: folder, env, stdio: ['pipe', 'pipe', 'ignore'] });
  agents.push(program);
  // Several can be on their way, and the answers come in any order.
  const waiting = new Map<number, (result: any) => void>();
  createInterface({ input: program.stdout! }).on('line', (line) => {
    const { id, result } = JSON.parse(line);
    waiting.get(id)?.(result);
    waiting.delete(id);
  });
  let last = 0;
  const write = (message: object) => program.stdin!.write(`${JSON.stringify({ jsonrpc: '2.0', ...message })}\n`);
  const say = (method: string, params: object) => {
    const id = ++last;
    const answer = new Promise<any>((resolve) => waiting.set(id, resolve));
    write({ id, method, params });
    return answer;
  };
  return {
    introduce: (clientInfo?: object) => say('initialize', { protocolVersion: '2025-11-25', capabilities: {}, clientInfo }),
    tools: async () => (await say('tools/list', {})).tools as { name: string }[],
    use: async (name: string, more: object = {}): Promise<Answer> => {
      const { content, isError } = await say('tools/call', { name, arguments: {}, ...more });
      return { text: content[0].text, failed: isError };
    },
    /** Does not want to wait for the last one any more. */
    giveUp: () => write({ method: 'notifications/cancelled', params: { requestId: last } }),
    quit: () => program.kill(),
    /** Whether an answer to the last one is still expected. */
    waits: () => waiting.has(last),
  };
}
