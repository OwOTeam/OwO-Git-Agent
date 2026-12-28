import { _electron, type ElectronApplication } from '@playwright/test';
import { spawn } from 'node:child_process';
import { existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { asks, started, works } from './lamps';
import { CALM, limits } from './limits';
import { keepQuiet } from './told';
import { call, expect, test, type World } from './world';

// The real window needs a screen. `desktop/README.md` says how to give it one.
const SHELL = join(import.meta.dirname, '../../desktop');
const PROGRAM = join(SHELL, 'node_modules/electron/dist', process.platform === 'win32' ? 'electron.exe' : 'electron');
test.skip(!process.env.OWO_SHELL_TEST, 'needs a screen');
test.skip(({ ui }) => ui !== 'glass', 'does not depend on the interface');

async function launch(world: World, link: string, ...more: string[]): Promise<ElectronApplication> {
  return _electron.launch({
    executablePath: PROGRAM,
    // The page follows the language of the system.
    env: { ...(process.env as Record<string, string>), LANGUAGE: 'en_US', LC_ALL: 'en_US.UTF-8' },
    args: [SHELL, `--link=${link}`, `--data=${join(world.folder, 'window')}`, ...more],
  });
}

/** How the window's program ends, without anything watching it. */
const run = (world: World, argument: string) =>
  new Promise<number | null>((resolve) =>
    spawn(PROGRAM, [SHELL, argument, `--data=${join(world.folder, 'window')}`], { stdio: 'ignore' }).on('exit', resolve),
  );

/** Notes what the boxes of the shell say, and answers each with this button. */
async function watchBoxes(app: ElectronApplication, button: number) {
  await app.evaluate(({ dialog }, response) => {
    const boxes: string[] = [];
    Object.assign(globalThis, { boxes });
    dialog.showMessageBox = async ({ message, detail }: { message: string; detail: string }) => {
      boxes.push(`${message} ${detail}`);
      // Long enough to look at it from outside before the program ends.
      await new Promise((done) => setTimeout(done, 3_000));
      return { response, checkboxChecked: false };
    };
  }, button);
  return () => app.evaluate(() => (globalThis as unknown as { boxes: string[] }).boxes);
}

const visible = (app: ElectronApplication) =>
  app.evaluate(({ BrowserWindow }) =>
    BrowserWindow.getAllWindows().map((window: { isVisible: () => boolean }) => window.isVisible()),
  );

test('the window shows only the service and gives the page nothing else', async ({ world }) => {
  const link = await world.start();
  const app = await launch(world, link);
  const page = await app.firstWindow();
  await expect(page.locator('.winbar')).toBeVisible();
  expect(await page.evaluate(() => [typeof process, typeof require, typeof module])).toEqual(
    Array(3).fill('undefined'),
  );
  expect(await page.evaluate(() => Object.keys(window.owoDesktop!).sort())).toEqual(
    ['chooseFolder', 'close', 'heard', 'onAsked', 'platform', 'setClosing', 'setColours', 'setTray', 'show'].sort(),
  );
  // Whatever would be opened outside is only noted here.
  await app.evaluate(({ shell }) => {
    const opened: string[] = [];
    Object.assign(globalThis, { opened });
    shell.openExternal = async (address: string) => void opened.push(address);
  });
  const home = page.url();
  await page.evaluate(() => {
    window.open('https://example.com/new');
    window.open('file:///etc/passwd');
    location.href = 'https://example.com/away';
  });
  await expect.poll(() => app.evaluate(() => (globalThis as unknown as { opened: string[] }).opened)).toHaveLength(2);
  expect(await app.evaluate(() => (globalThis as unknown as { opened: string[] }).opened)).toEqual([
    'https://example.com/new',
    'https://example.com/away',
  ]);
  expect(page.url()).toBe(home);
  expect(app.windows()).toHaveLength(1);
  const permission = (name: string) =>
    page.evaluate(
      async (wanted) => (await navigator.permissions.query({ name: wanted as PermissionName })).state,
      name,
    );
  expect(await permission('notifications')).toBe('granted');
  expect(await permission('geolocation')).toBe('denied');
  expect(await permission('camera')).toBe('denied');
  await app.evaluate(({ app: shell }) => shell.exit());
});

test('the user picks a folder in the window of the system, and the page learns only its path', async ({ world }) => {
  const shop = world.repo('group/shop');
  const app = await launch(world, await world.start());
  const page = await app.firstWindow();
  await expect(page.locator('.winbar')).toBeVisible();
  // The real one would wait for somebody. This one notes what it was asked for.
  await app.evaluate(({ dialog, BrowserWindow }, picked) => {
    const asked: object[] = [];
    Object.assign(globalThis, { asked });
    const answers = [
      { canceled: true, filePaths: [] },
      { canceled: false, filePaths: [picked, '/etc'] },
      { canceled: false, filePaths: [`${picked}/shop`] },
    ];
    dialog.showOpenDialog = async (parent: unknown, options: object) => {
      asked.push({ ...options, inside: parent === BrowserWindow.getAllWindows()[0] });
      await new Promise((done) => setTimeout(done, 300));
      return answers.shift()!;
    };
  }, join(world.projects, 'group'));
  const asked = () => app.evaluate(() => (globalThis as unknown as { asked: object[] }).asked);

  // Which edition this is comes first, also here.
  await page.getByRole('dialog', { name: 'OwO! Git Agent (Community)' }).getByRole('button', { name: 'Got it' }).click();
  await page.getByRole('main').getByRole('button', { name: 'Add projects' }).click();
  const field = page.getByRole('dialog').getByRole('textbox', { name: 'Folder' });
  const choose = page.getByRole('dialog').getByRole('button', { name: 'Choose folder' });
  // It begins at the nearest folder that is there.
  await field.fill(join(shop.path, 'not/yet'));
  await choose.click();
  await expect(choose).toBeEnabled();
  await expect(field).toHaveValue(join(shop.path, 'not/yet'));
  await choose.click();
  await expect(field).toHaveValue(join(world.projects, 'group'));
  await expect(page.getByText('Found 1 project. Choose and add.')).toBeVisible();
  const options = { defaultPath: shop.path, properties: ['openDirectory', 'createDirectory'], inside: true };
  expect(await asked()).toEqual([options, options]);

  // A second request while one is open does not open another, and both get its
  // answer: the page may have been loaded again in between.
  const both = page.evaluate(() => Promise.all([window.owoDesktop!.chooseFolder!(''), window.owoDesktop!.chooseFolder!('')]));
  expect(await both).toEqual([shop.path, shop.path]);
  expect(await asked()).toHaveLength(3);
  // Nor does anything that is only embedded in the page, or another page.
  await app.evaluate(({ ipcMain, BrowserWindow }) => {
    const handlers = (ipcMain as unknown as { _invokeHandlers: Map<string, (event: object, typed: string) => unknown> })._invokeHandlers;
    const { mainFrame } = BrowserWindow.getAllWindows()[0]!.webContents;
    const strangers = [null, { url: mainFrame.url }];
    Object.assign(globalThis, { refused: strangers.map((senderFrame) => handlers.get('owo:folder')!({ senderFrame }, '')) });
  });
  expect(await app.evaluate(() => (globalThis as unknown as { refused: unknown[] }).refused)).toEqual([null, null]);
  expect(await asked()).toHaveLength(3);
  await app.evaluate(({ app: shell }) => shell.exit());
});

test('the window reaches this computer only and loads nothing by itself', async ({ world }) => {
  const link = await world.start();
  const app = await launch(world, link);
  await expect((await app.firstWindow()).locator('.winbar')).toBeVisible();
  // `localhost` needs no network, so nothing is asked for if this fails.
  const found = (host: string) =>
    app.evaluate(
      ({ session }, name) =>
        session.defaultSession.resolveHost(name).then(
          () => 'found',
          (error: Error) => error.message,
        ),
      host,
    );
  expect(await found('127.0.0.1')).toBe('found');
  expect(await found('localhost')).toContain('ERR_NAME_NOT_RESOLVED');
  expect(await app.evaluate(({ session }) => session.defaultSession.isSpellCheckerEnabled())).toBe(false);
  // The folder itself is always there.
  const dictionaries = join(world.folder, 'window/Dictionaries');
  expect(existsSync(dictionaries) ? readdirSync(dictionaries) : []).toEqual([]);
  await app.evaluate(({ app: shell }) => shell.exit());
});

test('there is one window, which hides in the tray and comes back', async ({ world }) => {
  const link = await world.start();
  const app = await launch(world, link);
  const page = await app.firstWindow();
  await expect(page.locator('.winbar')).toBeVisible();
  await expect.poll(() => visible(app)).toEqual([true]);
  await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]!.close());
  await expect(page.locator('dialog[open]').filter({ hasText: 'What should closing the window do?' })).toHaveCount(1);
  expect(await visible(app)).toEqual([true]);
  await page.getByRole('radio', { name: /Keep it in the tray/ }).check();
  await page.getByRole('button', { name: 'Close window' }).click();
  await expect.poll(() => visible(app)).toEqual([false]);
  // Starting it again only brings the first one back.
  const second = await launch(world, link).catch(() => null);
  await second?.waitForEvent('close').catch(() => undefined);
  await expect.poll(() => visible(app)).toEqual([true]);
  await app.evaluate(({ app: shell }) => shell.exit());
});

test('quitting ends the service as well', async ({ world }) => {
  const link = await world.start();
  const origin = new URL(link).origin;
  const lives = () => fetch(`${origin}/api/v1/health`).then((answer) => answer.ok, () => false);
  const app = await launch(world, link);
  const page = await app.firstWindow();
  await expect(page.locator('.winbar')).toBeVisible();
  expect(await lives()).toBe(true);
  await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]!.close());
  await page.getByRole('radio', { name: /^Quit/ }).check();
  const ended = app.waitForEvent('close');
  await page.getByRole('button', { name: 'Close window' }).click();
  await ended;
  await expect.poll(lives, { timeout: 15_000 }).toBe(false);
});

test('at the start of the system only the tray appears, and an update can close it', async ({ world }) => {
  const link = await world.start();
  const app = await launch(world, link, '--in-tray');
  const page = await app.firstWindow();
  await expect(page.locator('.winbar')).toHaveCount(1);
  expect(await visible(app)).toEqual([false]);
  // Starting it like that again does not bring it forward.
  const again = await launch(world, link, '--in-tray').catch(() => null);
  await again?.waitForEvent('close').catch(() => undefined);
  expect(await visible(app)).toEqual([false]);
  const ended = app.waitForEvent('close');
  const leaving = await launch(world, link, '--leave').catch(() => null);
  await leaving?.waitForEvent('close').catch(() => undefined);
  await ended;
  expect(await run(world, '--leave')).toBe(0);
});

test('another program on the port never gets the link', async ({ world }) => {
  const { createServer } = await import('node:http');
  const seen: string[] = [];
  let answer = () => {};
  const ready = new Promise<void>((resolve) => (answer = resolve));
  const server = createServer((request, response) => {
    seen.push(request.url!);
    void ready.then(() => response.setHeader('content-type', 'application/json').end('{"app":"something-else"}'));
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  const { port } = server.address() as { port: number };
  const app = await launch(world, `http://127.0.0.1:${port}/#code=secret`);
  await expect.poll(() => seen).toEqual(['/api/v1/health']);
  const boxes = await watchBoxes(app, 1);
  answer();
  await expect.poll(boxes).toEqual([expect.stringContaining('Another program answers')]);
  expect(app.windows()).toHaveLength(0);
  await app.evaluate(({ app: shell }) => shell.exit()).catch(() => undefined);
  server.close();
});

test('a window whose page did not arrive loads it again, and asks in the end', async ({ world }) => {
  const app = await launch(world, await world.start());
  const page = await app.firstWindow();
  await expect(page.locator('.winbar')).toBeVisible();
  /** Loads the page again, and breaks that off this many times. */
  const breakOff = (times: number) =>
    app.evaluate(({ BrowserWindow, session }, left) => {
      type Answer = (reply: { cancel: boolean }) => void;
      const count = { broken: 0 };
      Object.assign(globalThis, { count });
      session.defaultSession.webRequest.onBeforeRequest((request: { resourceType: string }, answer: Answer) => {
        const cancel = request.resourceType === 'mainFrame' && count.broken < left;
        if (cancel) count.broken++;
        answer({ cancel });
      });
      BrowserWindow.getAllWindows()[0]!.webContents.reload();
    }, times);
  const broken = () => app.evaluate(() => (globalThis as unknown as { count: { broken: number } }).count.broken);
  await breakOff(2);
  await expect.poll(broken).toBe(2);
  await expect(page.locator('.winbar')).toBeVisible({ timeout: 15_000 });

  // The first time, and four more. The answer is to load it once again.
  const boxes = await watchBoxes(app, 0);
  await breakOff(5);
  await expect.poll(boxes, { timeout: 15_000 }).toEqual([expect.stringMatching(/did not load[^]*ERR_/)]);
  await expect(page.locator('.winbar')).toBeVisible({ timeout: 15_000 });
  expect(await broken()).toBe(5);

  // Nobody has to look at an empty window that cannot be closed.
  const ended = app.waitForEvent('close');
  await breakOff(Infinity);
  await expect.poll(boxes, { timeout: 15_000 }).toHaveLength(2);
  await app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]!.close());
  await ended;
});

test('the native tray restores the hidden window and opens the desk that asked', async ({ world }) => {
  const shop = started(world, 'A&B');
  asks(world, shop);
  works(world, shop);
  limits(world, { codex: [CALM] });
  const app = await launch(world, await world.start(), '--in-tray');
  const page = await app.firstWindow();
  await expect(page.locator('.winbar')).toHaveCount(1);
  type Item = { label: string; enabled: boolean; click: () => void };
  type Capture = { entries?: Item[] };
  // Capture the real menu built in the main process. Xvfb has no panel to click.
  await app.evaluate(({ Tray }) => {
    const install = Tray.prototype.setContextMenu;
    Tray.prototype.setContextMenu = function (menu: { items: Item[] }) {
      (globalThis as Capture).entries = menu.items;
      return install.call(this, menu);
    };
  });
  await keepQuiet(page.context(), { tellsEdition: false, tellsGuide: false, asksOnAdd: false });
  await call(page, 'POST', '/projects', { paths: [shop.path] });
  await page.reload();
  const labels = () => app.evaluate(() => (globalThis as Capture).entries?.slice(0, 6).map(({ label, enabled }) => [label, enabled]));
  await expect.poll(labels, { timeout: 15_000 }).toEqual([
    ['Waiting for your reply', false], ['A&&B: Which size shall the icons have?', true],
    ['In progress', false], ['A&&B: Claude Code · Running “Try everything”', true],
    ['Quota', false], ['Codex: 5 hours: 64% left', true],
  ]);
  expect(await visible(app)).toEqual([false]);
  await app.evaluate(() => (globalThis as Capture).entries![1]!.click());
  await expect.poll(() => visible(app)).toEqual([true]);
  await expect(page.getByRole('dialog', { name: 'Draw the icons' })).toBeVisible();
  await app.evaluate(({ app: shell }) => shell.exit());
});
