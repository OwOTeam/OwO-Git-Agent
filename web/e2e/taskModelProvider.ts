import { chmodSync, copyFileSync } from 'node:fs';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { join } from 'node:path';
import type { World } from './world';

const AGENTS = join(import.meta.dirname, '../../crates/engine/tests/agents');
const DRIVER = join(import.meta.dirname, '../../crates/app/tests/task_routes/agent.py');
export const MODEL = 'fixture-model';
export const CLOUD = `${MODEL}-cloud`;
export const KEY = ['only', 'fixture'].join('-');
export type Outcome = 'yes' | 'no' | 'unavailable' | 'unsupported' | 'hold';

/** Just the loopback relay stand-in, with the regular subscription lists behind it. */
export function taskAgents(world: World) {
  world.env.OWO_GIT_AGENT_CLAUDE = join(AGENTS, 'claude');
  const codex = join(world.folder, 'home/codex');
  copyFileSync(DRIVER, codex);
  chmodSync(codex, 0o700);
  copyFileSync(join(AGENTS, 'codex'), `${codex}-plan`);
  world.env.OWO_GIT_AGENT_CODEX = codex;
}

export async function taskProvider() {
  const fixture = { outcome: 'yes' as Outcome, models: [MODEL, CLOUD], showTags: true, probes: 0, abandoned: 0, turns: 0 };
  const server = createServer((request, response) => {
    const json = (body: object) => {
      response.setHeader('content-type', 'application/json');
      response.end(JSON.stringify(body));
    };
    if (request.url === '/api/tags' && fixture.showTags) return json({ models: [MODEL, CLOUD].map((name) => ({ name })) });
    if (request.url === '/api/show') return json({ model_info: { 'fixture.context_length': 8192 } });
    if (request.url === '/v1/models') return json({ data: fixture.models.map((id) => ({ id })) });
    if (request.url !== '/v1/chat/completions') {
      response.statusCode = 404;
      return response.end();
    }
    if (request.headers.authorization !== `Bearer ${KEY}`) {
      response.statusCode = 401;
      return response.end();
    }

    let body = '';
    request.setEncoding('utf8');
    request.on('data', (part) => { body += part; });
    request.on('end', () => {
      const probe = /Call echo once with word (\w+)/.exec(body)?.[1];
      if (probe) fixture.probes++;
      else fixture.turns++;
      const outcome = probe ? fixture.outcome : 'yes';
      if (outcome === 'hold') {
        response.on('close', () => { if (!response.writableFinished) fixture.abandoned++; });
        return;
      }
      if (outcome === 'unavailable' || outcome === 'unsupported') {
        response.statusCode = outcome === 'unavailable' ? 429 : 400;
        return response.end('{}');
      }
      const called = probe && outcome === 'yes' && !body.includes('"role":"tool"');
      const delta = called
        ? { tool_calls: [{ index: 0, id: 'tool-1', type: 'function', function: { name: 'echo', arguments: JSON.stringify({ word: probe }) } }] }
        : { content: outcome === 'yes' && probe ? probe : 'finished' };
      const chunk = { choices: [{ delta, finish_reason: called ? 'tool_calls' : 'stop' }],
        usage: { prompt_tokens: 8, completion_tokens: 2 } };
      response.setHeader('content-type', 'text/event-stream');
      response.end(`data: ${JSON.stringify(chunk)}\n\ndata: [DONE]\n\n`);
    });
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  return Object.assign(fixture, {
    url: `http://127.0.0.1:${(server.address() as AddressInfo).port}/v1`,
    close: () => { server.closeAllConnections(); server.close(); },
  });
}
