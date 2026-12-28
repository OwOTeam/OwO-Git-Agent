import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, it } from 'vitest';
import { TOOLS } from '../src/features/mcp/ownTools';

const engine = (file: string) => readFileSync(join(__dirname, '../../crates/engine/src/workspace', file), 'utf8');

it('lists every tool that outside agents get, and marks the ones that need consent', () => {
  const free = /FREE_TOOLS: \[&str; \d+\] = \[([^\]]*)\]/.exec(engine('tools.rs'))![1]!;
  const names = [...free.matchAll(/"([a-z_]+)"/g)].map((match) => match[1]);
  expect(TOOLS.filter((tool) => !tool.asks).map((tool) => tool.id)).toEqual(names);
  expect(TOOLS.filter((tool) => tool.asks).map((tool) => tool.id)).toEqual(['ask_talk', 'request_git']);
  expect(engine('tools/conversations.rs')).toContain('name: "ask_talk"');
  expect(engine('requests/mod.rs')).toContain('name: "request_git"');
});
