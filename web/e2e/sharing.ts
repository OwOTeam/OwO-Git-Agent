import type { Page } from '@playwright/test';
import { realpathSync } from 'node:fs';
import type { Sharing } from '../src/api/requests';
import type { Project } from '../src/api/types';
import { connect } from './agents';
import { call, type Repo, type World } from './world';

export async function reader(page: Page, world: World, repo: Repo) {
  const agent = connect(page, world, repo.path);
  await agent.introduce({ name: 'codex-mcp-client', version: '1' });
  return agent;
}

export async function project(page: Page, repo?: Repo): Promise<Project> {
  const { projects }: { projects: Project[] } = await call(page, 'GET', '/projects');
  const path = repo && realpathSync(repo.path);
  const found = path ? projects.find((entry) => entry.path === path) : projects[0];
  if (!found) throw new Error('The project was not added');
  return found;
}

export const sharing = (page: Page): Promise<Sharing> => call(page, 'GET', '/agents/sharing');

export async function permitCode(page: Page, repo?: Repo) {
  const before = await project(page, repo);
  await call(page, 'PUT', `/projects/${before.id}`, { ...before, ai_policy: 'allow' });
  return before.id;
}

export async function permissions(page: Page) {
  await page.keyboard.press('Control+,');
  const settings = page.getByRole('dialog', { name: /^(Settings|Einstellungen|设置)$/ });
  const name = /^(Permissions|Berechtigungen|许可)$/;
  await settings.getByRole('tab', { name }).click();
  return settings.getByRole('tabpanel', { name });
}
