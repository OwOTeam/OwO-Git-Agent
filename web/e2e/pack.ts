import type { Page } from '@playwright/test';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import type { World } from './world';

/** The question about the skill pack, for the tests of what it does. */
export const NAME = 'work-with-owo-git-agent';
export const user = (world: World) => join(world.folder, 'home/user');

/** Agents that are on this computer, and a program that may ask. */
export function prepare(world: World, agents = ['.claude', '.codex', '.gemini/settings.json'], more: object = {}) {
  for (const agent of agents) {
    const path = join(user(world), agent);
    if (agent.endsWith('.json')) {
      mkdirSync(dirname(path), { recursive: true });
      writeFileSync(path, '{}');
    } else {
      mkdirSync(path, { recursive: true });
    }
  }
  const file = join(world.folder, 'home/settings.json');
  const saved = JSON.parse(readFileSync(file, 'utf8'));
  writeFileSync(file, JSON.stringify({ ...saved, content: { ...saved.content, offer_skill_pack: true, ...more } }));
}

export function shop(world: World, name = 'shop') {
  const repo = world.repo(name);
  repo.write('a.txt', 'a\n');
  repo.commit('feat: start');
  return repo;
}

export const question = (page: Page) => page.getByRole('dialog', { name: 'Give your agents the skill pack?' });

export async function settings(page: Page) {
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('tab', { name: 'Skills' }).click();
}

export const project = (page: Page, name: string) => page.getByRole('navigation').getByRole('button', { name: new RegExp(`^${name}`) });
