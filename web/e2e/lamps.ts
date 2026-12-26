import { realpathSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { InterfaceId } from '../src/api/types';
import type { Light, ProjectLamp } from '../src/api/follow';
import { agentsOf, placeOf, user, uses, write } from './atWork';
import { call, type Repo, type World } from './world';
import { says } from './workshop';

/** The page looks again every five seconds, and a lamp stays on for a quarter of a minute. */
export const SOON = { timeout: 15_000 };
export const LATER = { timeout: 30_000 };

/** Leaves a conversation in this project, where Claude Code would, and what it says about itself. */
function leaves(world: World, repo: Repo, title: string, is: 'busy' | 'idle', ...lines: object[]) {
  const cwd = realpathSync(repo.path);
  const id = title.toLowerCase().replaceAll(' ', '-');
  const [first, ...rest] = lines;
  write(join(placeOf(world, cwd), `${id}.jsonl`), [{ type: 'custom-title', customTitle: title }, { ...first, cwd }, ...rest]);
  write(join(agentsOf(world), `sessions/${id}.json`), [{ sessionId: id, status: is }]);
}

export const works = (world: World, repo: Repo, title = 'Repair the sorting') =>
  leaves(world, repo, title, 'busy', user(4, title), uses(1, `t-${title}`, 'Bash', { command: 'npm test', description: 'Try everything' }));

export const asks = (world: World, repo: Repo) => {
  const options = [{ label: 'Small', description: 'As before' }, { label: 'Large', description: 'Easier to see' }];
  const questions = [{ question: 'Which size shall the icons have?', header: 'Size', multiSelect: false, options }];
  leaves(world, repo, 'Draw the icons', 'idle', user(4, 'Draw the icons'), uses(2, 'q', 'AskUserQuestion', { questions }));
};

export const isOut = (world: World, repo: Repo) => {
  const answer = says(2, 'x', 'No answer this time');
  const refused = { ...answer, message: { ...answer.message, model: '<synthetic>' }, isApiErrorMessage: true, error: 'rate_limit' };
  leaves(world, repo, 'Print the list', 'idle', user(4, 'Print the list'), refused);
};

export function started(world: World, name: string) {
  const repo = world.repo(name);
  repo.write('a.txt', 'a\n');
  repo.commit('feat: start');
  return repo;
}

export const side = (page: Page) => page.locator('.side, .sidebar');
/** The row of a project, whatever else is in the list. */
export const row = (page: Page, name: string) => side(page).locator('li.proj, li.row').filter({ has: page.locator('button').filter({ hasText: name }) });
export const lamp = (page: Page, name: string) => side(page).getByRole('button', { name: new RegExp(`in ${name}\\. Show the desks$`) });
export const beat = (page: Page) => page.evaluate(() => document.documentElement.dataset.beat ?? null);
/** Of the lamps that can be seen. In the classic interface, the button for a narrow window is always in the page. */
export const strengths = (page: Page) =>
  page.locator('.lamp-dots > i').evaluateAll((dots) => dots.filter((dot) => dot.checkVisibility()).map((dot) => Number(getComputedStyle(dot).opacity)));
export const opener = (page: Page, ui: InterfaceId) => page.locator(ui === 'glass' ? '.side-toggle' : '.topbar .only-narrow');

/** What the service would answer, for what takes long or happens at once. */
export async function pretend(page: Page) {
  let answer: ProjectLamp[] = [];
  let count = 0;
  await page.route('**/api/v1/agents/lamps', async (route) => {
    count += 1;
    await route.fulfill({ json: answer });
  });
  return {
    count: () => count,
    /** Also shows it, without waiting for the clock. */
    say: async (lamps: ProjectLamp[]) => {
      answer = lamps;
      const read = page.waitForResponse('**/api/v1/agents/lamps');
      await page.evaluate(() => window.dispatchEvent(new Event('focus')));
      await (await read).finished();
    },
  };
}

export const lit = (project: string, light: Light, more: Partial<ProjectLamp> = {}): ProjectLamp => ({
  project, light, agent: 'claude', id: 'x', doing: { kind: 'runs', note: '', category: 'test' }, since: Math.floor(Date.now() / 1000) - 200, others: 0, back_at: null, ...more,
});

export const idOf = async (page: Page, name: string): Promise<string> =>
  (await call(page, 'GET', '/projects')).projects.find((project: { name: string }) => project.name === name).id;
