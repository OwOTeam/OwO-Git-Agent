import { expect, type BrowserContext, type Page } from '@playwright/test';
import { spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, join } from 'node:path';
import type { InterfaceId } from '../src/api/types';
import { Model } from './model';
import { test as base } from './phones';
import { freePort } from './port';
import { Repo } from './repo';
import { keepQuiet, type Tells } from './told';

export const PROGRAM = process.env.OWO_GIT_AGENT_BIN ?? join(import.meta.dirname, '../../target/debug/owo-git-agent');

/** The program with its own settings folder, and a folder for repositories. */
export class World {
  readonly folder = mkdtempSync(join(tmpdir(), 'owo-e2e-'));
  readonly projects = join(this.folder, 'projects');
  /** More variables for the program. */
  readonly env: Record<string, string> = {};
  /** What the program asked the system to open, line by line. */
  readonly opened = join(this.folder, 'opened');
  private service: ChildProcess | undefined;
  private readonly typed: ChildProcess[] = [];

  constructor(ui: InterfaceId) {
    mkdirSync(join(this.folder, 'home'), { recursive: true });
    // The questions and the guide have tests of their own.
    const content = {
      interface: ui,
      confirm_changes: false,
      guide_done: true,
      read_claude: true,
      read_codex: true,
      offer_skill_pack: false,
    };
    const settings = { schema_version: 1, content };
    writeFileSync(join(this.folder, 'home/settings.json'), JSON.stringify(settings));
    // The program can change settings for all repositories, and keys. It must
    // never reach those of whoever runs the tests.
    writeFileSync(join(this.folder, 'gitconfig'), '[user]\n\tname = Ann\n\temail = ann@example.com\n');
    mkdirSync(join(this.folder, 'gnupg'), { mode: 0o700 });
    // Opening something would start a real program on the screen of whoever runs the tests.
    mkdirSync(join(this.folder, 'bin'));
    const opener = `#!/bin/sh\nprintf '%s\\n' "$1" >> '${this.opened}'\n`;
    writeFileSync(join(this.folder, 'bin/xdg-open'), opener, { mode: 0o755 });
  }

  repo(name: string) {
    return Repo.create(join(this.projects, name));
  }

  /** Writes a Sublime Merge session that lists these folders. */
  sublimeMerge(paths: string[]) {
    const folder = join(this.folder, 'config/sublime-merge/Local');
    mkdirSync(folder, { recursive: true });
    writeFileSync(join(folder, 'Session.sublime_session'), JSON.stringify({ recent: paths.map((path) => ({ path })) }));
  }

  /** Returns the sign-in link. Another test may grab the free port first. */
  async start(tries = 3): Promise<string> {
    try {
      return await this.launch(await freePort());
    } catch (error) {
      if (tries <= 1) throw error;
      return this.start(tries - 1);
    }
  }

  /** Types a command in a terminal, in the folder of a project, so that it waits in the line. */
  queue(repo: Repo, ...words: string[]) {
    // How full the disk is must not matter.
    const args = ['queue', '--space', '0', '--', ...words];
    const typed = spawn(PROGRAM, args, { cwd: repo.path, env: this.variables(), stdio: 'ignore' });
    this.typed.push(typed);
    return new Promise<number | null>((resolve) => typed.once('exit', resolve));
  }

  /** A program that does nothing until `end` is called. */
  tool(name: string) {
    const end = join(this.folder, `${name}-may-end`);
    const script = `#!/bin/sh\nwhile [ ! -e '${end}' ]; do sleep 0.1; done\n`;
    writeFileSync(join(this.folder, 'bin', name), script, { mode: 0o755 });
    return { end: () => writeFileSync(end, '') };
  }

  private variables() {
    const env: NodeJS.ProcessEnv = {
      ...process.env,
      PATH: join(this.folder, 'bin') + delimiter + process.env.PATH,
      OWO_GIT_AGENT_HOME: join(this.folder, 'home'),
      XDG_CONFIG_HOME: join(this.folder, 'config'),
      GIT_CONFIG_GLOBAL: join(this.folder, 'gitconfig'),
      GNUPGHOME: join(this.folder, 'gnupg'),
      // Never the real ones, which would use up the plan of whoever runs this.
      CLAUDE_CONFIG_DIR: join(this.folder, 'claude'),
      OWO_GIT_AGENT_CLAUDE: '/no/claude',
      OWO_GIT_AGENT_CODEX: '/no/codex',
      OWO_GIT_AGENT_ANTIGRAVITY: '/no/antigravity',
      OWO_GIT_AGENT_CHATGPT: 'http://127.0.0.1:1',
      OWO_GIT_AGENT_MCP_MARKET: 'http://127.0.0.1:1',
      ...this.env,
    };
    for (const name of Object.keys(env)) if (name.endsWith('_API_KEY') || name.startsWith('ANTHROPIC_')) delete env[name];
    // These tests can wait in a line themselves, or be started by an agent.
    for (const name of ['OWO_GIT_AGENT_QUEUED', 'CLAUDECODE', 'CODEX_THREAD_ID']) delete env[name];
    return env;
  }

  private launch(port: number) {
    const env = this.variables();
    const service = spawn(PROGRAM, ['serve', '--port', String(port)], { env, stdio: ['ignore', 'pipe', 'ignore'] });
    this.service = service;
    return new Promise<string>((resolve, reject) => {
      let text = '';
      service.stdout.on('data', (part) => {
        text += part;
        const link = text.match(/http:\S+/)?.[0];
        if (link) resolve(link);
      });
      service.on('exit', (code) => reject(new Error(`service ended with ${code}`)));
    });
  }

  /** The user closes the program. Its data stays. */
  async close() {
    this.service!.removeAllListeners('exit');
    this.service!.kill();
    if (!(await this.endsWithin(20_000))) throw new Error('the service does not end');
  }

  /** As after an update. */
  async startAgain() {
    await this.close();
    return this.start();
  }

  /** Whether the service ends by itself within this time. */
  async endsWithin(milliseconds: number) {
    const service = this.service!;
    service.removeAllListeners('exit');
    if (service.exitCode !== null) return true;
    const ended = new Promise<boolean>((resolve) => service.once('exit', () => resolve(true)));
    return Promise.race([ended, new Promise<boolean>((resolve) => setTimeout(resolve, milliseconds, false))]);
  }

  stop() {
    for (const command of this.typed) command.kill();
    this.service?.removeAllListeners('exit');
    this.service?.kill();
    // Ends the helper of GnuPG that belongs to this folder.
    spawnSync('gpgconf', ['--homedir', join(this.folder, 'gnupg'), '--kill', 'all']);
    // What the service has started may still write something down. A retry of
    // `rmSync` does not look for new files, so it begins again.
    for (let tries = 1; ; tries++) {
      try {
        return rmSync(this.folder, { recursive: true, force: true, maxRetries: 2, retryDelay: 100 });
      } catch (error) {
        if (tries === 5) throw error;
      }
    }
  }
}

/** Calls the service as the signed-in page does. */
export async function call(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const response = await fetch(`/api/v1${path}`, {
        method: method as string,
        headers: {
          authorization: `Bearer ${localStorage.getItem('owo-token')}`,
          'content-type': 'application/json',
        },
        body: body === undefined ? undefined : JSON.stringify(body),
      });
      if (!response.ok) throw new Error(await response.text());
      return response.status === 204 ? null : response.json();
    },
    [method, path, body] as const,
  );
}

/** Signs in, adds the repositories, and shows the first one. */
export async function open(page: Page, world: World, repos: Repo[]) {
  await page.goto(await world.start());
  // The project list is a drawer on narrow screens, so wait for the frame.
  // Starting the program takes a while on a busy computer.
  await expect(page.locator('main')).toBeVisible({ timeout: 20_000 });
  if (repos.length) {
    await call(page, 'POST', '/projects', { paths: repos.map((repo) => repo.path) });
    await page.reload();
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  }
}

export async function speak(page: Page, language: 'de' | 'en' | 'zh-CN') {
  await call(page, 'PUT', '/settings', { ...(await call(page, 'GET', '/settings')), language });
  await page.reload();
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
}

export async function useModel(page: Page, model: Model) {
  await call(page, 'PUT', '/providers/custom', { base_url: model.url, model: 'large', key: null });
  const settings = await call(page, 'GET', '/settings');
  await call(page, 'PUT', '/settings', { ...settings, default_provider: 'custom' });
  await page.reload();
}

export interface Options extends Tells {
  ui: InterfaceId;
}

/** Of the test that runs now. Some have none, so the program must not ask for one. */
const contexts = new Set<BrowserContext>();

/**
 * A test can end while the page still waits for an answer that goes through `route.fetch`. When the program is
 * stopped, that breaks off, and a test that has passed or was skipped would fail.
 */
async function forgetRoutes() {
  const pages = [...contexts].flatMap((context) => context.pages());
  await Promise.all(pages.map((page) => page.unrouteAll({ behavior: 'ignoreErrors' })));
}

export const test = base.extend<Options & { world: World; model: Model }>({
  ui: ['classic', { option: true }],
  tellsEdition: [false, { option: true }],
  tellsGuide: [false, { option: true }],
  asksOnAdd: [false, { option: true }],
  context: async ({ context, tellsEdition, tellsGuide, asksOnAdd }, use) => {
    await keepQuiet(context, { tellsEdition, tellsGuide, asksOnAdd });
    contexts.add(context);
    await use(context);
    contexts.delete(context);
  },
  world: async ({ ui }, use) => {
    const world = new World(ui);
    await use(world);
    await forgetRoutes().finally(() => world.stop());
  },
  model: async ({}, use) => {
    const model = await Model.start();
    await use(model);
    model.stop();
  },
});

/** Shows a view. On phones some of them are behind "More". */
export async function openView(page: Page, name: string) {
  // Some views say how much there is, such as "Changes 2".
  const tab = page.getByRole('tab', { name: new RegExp(`^${name}( \\d+)?$`) });
  // What fits, and whether there are conflicts, is known a moment later.
  const more = page.locator('.more-views > button');
  const item = page.getByRole('menuitemradio', { name, exact: true });
  await expect(tab.or(more).filter({ visible: true }).first()).toBeVisible();
  // In a window that has just become narrower, the tab can go behind "More" while it is clicked.
  await expect(async () => {
    if (await tab.isVisible()) return tab.click({ timeout: 2_000 });
    if (!(await item.isVisible())) await more.click({ timeout: 2_000 });
    await item.click({ timeout: 2_000 });
  }).toPass();
}

export async function openBoardPart(page: Page, part: 'cards' | 'tasks' | 'talks' | 'desks') {
  const language = await page.locator('html').getAttribute('lang');
  await openView(page, language === 'zh-CN' ? '看板' : 'Board');
  const tab = page.locator(`[data-tour="board-part-${part}"]`);
  if (await tab.getAttribute('aria-pressed') !== 'true') await tab.click();
}

export const openTasks = (page: Page) => openBoardPart(page, 'tasks');

/** Agrees to the question on top. Everything that changes a repository asks first. */
export const agree = (page: Page, name: string) =>
  page.getByRole('dialog').last().getByRole('button', { name, exact: true }).click();

/** Fetch, pull or push. The glass interface shows one and has the rest in a menu. */
export async function sync(page: Page, ui: InterfaceId, name: 'Fetch' | 'Pull' | 'Push') {
  const button = page.getByRole('button', { name: new RegExp(`^${name}`) });
  if (ui === 'glass' && !(await button.isVisible())) {
    await page.getByRole('button', { name: 'More ways to sync' }).click();
    await page.getByRole('menuitem', { name: new RegExp(`^${name}`) }).click();
  } else {
    await button.click();
  }
}

/** Opens the preview of bringing a branch in and returns its area. */
export async function plan(page: Page, ui: InterfaceId, source: string, target: string) {
  await page.getByRole('tab', { name: 'Branches and backups' }).click();
  if (ui === 'glass') {
    await page.getByRole('list', { name: 'On this computer' }).getByRole('button', { name: source }).click();
    return page.getByRole('region', { name: `Bring ${source} into ${target}`, exact: true });
  }
  await page.getByRole('button', { name: `Bring in ${source}` }).click();
  return page.getByRole('dialog');
}

/** Opens a backup and starts restoring it. */
export async function restore(page: Page, ui: InterfaceId, name: string) {
  await page.getByRole('tab', { name: 'Branches and backups' }).click();
  if (ui === 'glass') {
    await page.getByRole('button', { name: 'Backups', exact: true }).click();
    await page.getByRole('list', { name: 'Backups' }).getByRole('button', { name }).click();
    await page.getByRole('button', { name: 'Restore' }).click();
  } else {
    await page.getByRole('listitem').filter({ hasText: name }).getByRole('button', { name: 'Restore' }).click();
  }
}

/** `topic` (current) and `main` both change line 2 of `greeting.txt`. */
export function diverged(world: World, name = 'shop') {
  const repo = world.repo(name);
  repo.write('greeting.txt', 'title\nhello\nend\n');
  repo.commit('feat: greet');
  repo.git('switch', '-q', '-c', 'topic');
  repo.write('greeting.txt', 'title\nhello from topic\nend\n');
  repo.commit('feat: greet from topic');
  repo.git('switch', '-q', 'main');
  repo.write('greeting.txt', 'title\nhello from main\nend\n');
  repo.commit('feat: greet from main');
  repo.git('switch', '-q', 'topic');
  return repo;
}

export { expect, Model, Repo };

/** The next saving of a text waits until `now`, as with a slow disk. */
export async function holdSaving(page: Page) {
  let now = () => {};
  const waits = new Promise<void>((done) => (now = done));
  await page.route('**/edit', async (route) => {
    await waits;
    await route.continue();
  });
  return { asked: page.waitForRequest('**/edit'), now: () => now() };
}
