import { test as base, expect, type Page } from '@playwright/test';
import { execFileSync, spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { devNull, tmpdir } from 'node:os';
import { delimiter, dirname, join } from 'node:path';
import type { InterfaceId } from '../src/api/types';
import { freePort } from './port';

export const PROGRAM = process.env.OWO_GIT_AGENT_BIN ?? join(import.meta.dirname, '../../target/debug/owo-git-agent');

/** A real repository. */
export class Repo {
  constructor(readonly path: string) {}

  static create(path: string) {
    mkdirSync(path, { recursive: true });
    const repo = new Repo(path);
    repo.git('init', '-q', '-b', 'main');
    repo.git('config', 'user.name', 'Ann');
    repo.git('config', 'user.email', 'ann@example.com');
    repo.git('config', 'commit.gpgsign', 'false');
    return repo;
  }

  git(...args: string[]) {
    // Independent of the settings of whoever runs the tests, such as signing.
    // Looking must not lock the index, or the program finds it in use.
    // Without a name, Git takes the one of the account, but not on every computer.
    const guess = { GIT_CONFIG_COUNT: '1', GIT_CONFIG_KEY_0: 'user.useConfigOnly', GIT_CONFIG_VALUE_0: 'true' };
    const env = { ...process.env, ...guess, GIT_CONFIG_GLOBAL: devNull, GIT_OPTIONAL_LOCKS: '0' };
    return execFileSync('git', args, { cwd: this.path, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], env }).trim();
  }

  write(file: string, text: string) {
    mkdirSync(dirname(join(this.path, file)), { recursive: true });
    writeFileSync(join(this.path, file), text);
  }

  read(file: string) {
    return readFileSync(join(this.path, file), 'utf8');
  }

  commit(subject: string) {
    this.git('add', '--all');
    this.git('commit', '-q', '-m', subject);
  }
}

/** Pretends to be an OpenAI-compatible model on this computer. */
export class Model {
  reply = 'ok';
  /** Tools it uses first, one round after the other. Then it replies. */
  rounds: { name: string; input: object }[][] = [];
  /** What is left on the account, as DeepSeek reports it. */
  balance = '50.00';
  /** The same account in dollars. `null` for one that has only yuan. */
  dollars: string | null = null;
  readonly requests: string[] = [];
  /** Models it offers. */
  names = ['small', 'large'];
  private constructor(private readonly server: Server) {}

  static async start() {
    const server = createServer();
    const model = new Model(server);
    server.on('request', (request, response) => {
      let body = '';
      request.on('data', (part) => (body += part));
      request.on('end', () => {
        if (request.url?.endsWith('/models')) {
          response.setHeader('content-type', 'application/json');
          response.end(JSON.stringify({ data: model.names.map((id) => ({ id })) }));
          return;
        }
        if (request.url === '/api/tags') {
          response.setHeader('content-type', 'application/json');
          response.end(JSON.stringify({ models: model.names.map((name) => ({ name })) }));
          return;
        }
        if (request.url === '/user/balance') {
          const info = (currency: string, amount: string) => ({ currency, total_balance: amount, granted_balance: '0.00', topped_up_balance: amount });
          const infos = [info('CNY', model.balance), ...(model.dollars === null ? [] : [info('USD', model.dollars)])];
          response.setHeader('content-type', 'application/json');
          response.end(JSON.stringify({ is_available: Number(model.balance) > 0, balance_infos: infos }));
          return;
        }
        model.requests.push(body);
        response.setHeader('content-type', 'text/event-stream');
        const calls = body.includes('"tools"') ? model.rounds.shift() : undefined;
        if (calls) {
          const tool_calls = calls.map(({ name, input }, index) => ({
            index, id: `call-${index}`, type: 'function', function: { name, arguments: JSON.stringify(input) },
          }));
          response.write(`data: ${JSON.stringify({ choices: [{ delta: { tool_calls } }] })}\n\n`);
          response.end(`data: ${JSON.stringify({ choices: [{ delta: {}, finish_reason: 'tool_calls' }] })}\n\n`);
          return;
        }
        for (const part of model.reply.match(/[\s\S]{1,12}/g) ?? []) {
          response.write(`data: ${JSON.stringify({ choices: [{ delta: { content: part } }] })}\n\n`);
        }
        const usage = { prompt_tokens: 1200, completion_tokens: 10, prompt_tokens_details: { cached_tokens: 200 } };
        const last = { choices: [{ delta: {}, finish_reason: 'stop' }], usage };
        response.end(`data: ${JSON.stringify(last)}\n\ndata: [DONE]\n\n`);
      });
    });
    await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
    return model;
  }

  get url() {
    return `http://127.0.0.1:${(this.server.address() as AddressInfo).port}/v1`;
  }

  stop() {
    this.server.closeAllConnections();
    this.server.close();
  }
}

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
      OWO_GIT_AGENT_CHATGPT: 'http://127.0.0.1:1',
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

  /** As after an update. Its data stays. */
  async startAgain() {
    this.service!.removeAllListeners('exit');
    this.service!.kill();
    if (!(await this.endsWithin(20_000))) throw new Error('the service does not end');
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

export interface Options {
  ui: InterfaceId;
  /** Which edition this is, at the start. It would be in the way of the other tests. */
  tellsEdition: boolean;
}

export const test = base.extend<Options & { world: World; model: Model }>({
  ui: ['classic', { option: true }],
  tellsEdition: [false, { option: true }],
  context: async ({ context, tellsEdition }, use) => {
    if (!tellsEdition) await context.addInitScript(() => sessionStorage.setItem('owo-edition-seen', ''));
    await use(context);
  },
  world: async ({ ui }, use) => {
    const world = new World(ui);
    await use(world);
    world.stop();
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
  // Right after the window became narrower, the tab can go behind "More" while it is being clicked.
  await expect(async () => {
    const place = (await item.isVisible()) ? item : (await tab.isVisible()) ? tab : more;
    await place.click({ timeout: 2_000 });
    if (place === more) await item.click({ timeout: 2_000 });
  }).toPass();
}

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

export { expect };
