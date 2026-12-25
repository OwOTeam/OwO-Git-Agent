import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { call, open, type World } from './world';

export const DAY = 24 * 60 * 60;

/** A day as the calendar names it. Days begin at midnight here, not in London:
 * shortly after midnight, that is not the same day. */
export const dayAgo = (back: number) => new Date(Date.now() - back * DAY * 1000).toLocaleDateString('sv');

/** A line of the ledger. Fields that are missing were unknown to earlier versions. */
interface Spent {
  at: number;
  project: string;
  provider: string;
  model: string;
  local: boolean;
  feature: string;
  tokens: { input: number; cached: number; cache_write: number; output: number } | null;
  cost: number | null;
  paid?: 'plan' | 'key';
  time?: number;
  writing?: number;
  failed?: string;
  reached?: false;
}

/** What an earlier month could look like, written as the program writes it. */
export function earlier(world: World, project: string, more: Spent[] = []) {
  const now = Math.floor(Date.now() / 1000);
  const line = (
    days: number,
    provider: string,
    model: string,
    feature: string,
    input: number,
    cost: number | null,
  ) => ({
    at: now - days * DAY,
    project: feature === 'test' ? '' : project,
    provider,
    model,
    local: provider === 'ollama',
    feature,
    tokens: { input, cached: input * 2, cache_write: 0, output: 900 },
    cost,
  });
  const lines = [
    ...Array.from({ length: 24 }, (_, at) =>
      line(at, 'anthropic', 'claude-sonnet-5-6', 'chat', 9000 + at * 400, 28_000_000 + at * 900_000),
    ),
    ...Array.from({ length: 12 }, (_, at) =>
      line(at * 2, 'deepseek', 'deepseek-flash', 'commit_message', 4000, 2_160_000),
    ),
    line(3, 'ollama', 'qwen3:8b', 'board', 12_000, 0),
    line(5, 'custom', 'house-model', 'conflict', 5000, null),
    line(6, 'custom', 'house-model', 'test', 20, null),
    // Agents are counted for themselves.
    line(2, 'codex', 'gpt-codex', 'task', 7000, null),
    line(2, 'claude-code', 'claude-opus-5-6', 'task', 30_000, null),
    ...more,
  ];
  write(world, lines);
}

/** Puts lines into the ledger, instead of those that are there. */
export function write(world: World, lines: Spent[]) {
  const folder = join(world.folder, 'home/usage');
  mkdirSync(folder, { recursive: true });
  const months = new Map<string, string>();
  for (const item of lines) {
    const month = new Date(item.at * 1000).toISOString().slice(0, 7);
    months.set(month, `${months.get(month) ?? ''}${JSON.stringify(item)}\n`);
  }
  for (const [month, text] of months) writeFileSync(join(folder, `${month}.jsonl`), text);
}

export async function start(page: Page, world: World) {
  const repo = world.repo('shop');
  repo.write('a.txt', '1\n');
  repo.commit('feat: start');
  await open(page, world, [repo]);
  const { projects } = await call(page, 'GET', '/projects');
  return projects[0].id as string;
}

export async function openUsage(page: Page) {
  await page.getByRole('button', { name: 'Settings' }).first().click();
  await page.getByRole('tab', { name: 'Usage' }).click();
}
