import { randomBytes } from 'node:crypto';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { Transfer } from '../src/api/transfers';
import { call, type Repo, type World } from './world';

/** The stand-in for `ssh` that the tests of the engine use, too. It says what the options mean. */
export const LINE = join(import.meta.dirname, '../../crates/engine/tests/remotes/ssh');
export const MEGABYTE = 1024 * 1024;

/** A new `origin` that is reached through a line with these options. Everything so far is there. */
export function behind(world: World, repo: Repo, options: string) {
  const bare = world.repo(`${repo.path.split('/').at(-1)}-server`);
  bare.git('config', 'core.bare', 'true');
  repo.git('remote', 'add', 'origin', bare.path);
  repo.git('push', '-q', '-u', 'origin', 'main');
  repo.git('remote', 'set-url', 'origin', `ssh://server${bare.path}`);
  repo.git('config', 'ssh.variant', 'simple');
  const line = (now: string) => repo.git('config', 'core.sshCommand', `'${LINE}' ${now}`);
  line(options);
  return { bare, line };
}

/** A commit with a file that cannot be made smaller. */
export function commitLarge(repo: Repo, name: string, bytes: number) {
  writeFileSync(join(repo.path, name), randomBytes(bytes));
  repo.commit(`feat: add ${name}`);
}

const PUSH: Transfer = {
  id: 1,
  project: '',
  kind: 'push',
  rehearsal: false,
  step: 'uploading',
  done: 107,
  total: 284,
  bytes: 45_000_000,
  speed: 2_100_000,
  load: { bytes: 120_000_000, commits: 3, files: 214, largest: { path: 'media/video.mp4', bytes: 80_000_000 } },
  remote: { name: 'origin', github: true, number: 1, count: 1 },
  running: 21,
  silent: 0,
  can_stop: true,
  stopping: false,
  end: null,
};

/** Says how far something is, without anything going on. So every state can be looked at in peace. */
export async function pretend(page: Page) {
  let list: Transfer[] = [];
  const { projects } = (await call(page, 'GET', '/projects')) as { projects: { id: string }[] };
  await page.route('**/api/v1/transfers', (route) => route.fulfill({ json: list }));
  let next = 1;
  return {
    /** To say that something belongs to another one than its place says. */
    projects: projects.map(({ id }) => id),
    /** One for each project, in this order. */
    show: async (...states: Partial<Transfer>[]) => {
      // Without anything under way, the page looks only now and then, so it is opened again. The old
      // one has to be gone before: it would take the result, and that is said only once.
      const address = page.url();
      await page.goto('about:blank');
      list = states.map((state, at) => ({ ...PUSH, id: next + at, project: projects[at % projects.length]!.id, ...state }));
      await page.goto(address);
    },
    change: (...states: Partial<Transfer>[]) => {
      list = list.map((one, at) => ({ ...one, ...states[at] }));
    },
    fresh: () => {
      next += 10;
    },
    idOf: (at: number) => next + at,
  };
}
