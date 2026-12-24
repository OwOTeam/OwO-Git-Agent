import { _electron, type ElectronApplication } from '@playwright/test';
import { spawn } from 'node:child_process';
import { existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test, type World } from './world';

// The real window needs a screen. `desktop/README.md` says how to give it one.
const SHELL = join(import.meta.dirname, '../../desktop');
const PROGRAM = join(SHELL, 'node_modules/electron/dist', process.platform === 'win32' ? 'electron.exe' : 'electron');
test.skip(!process.env.OWO_SHELL_TEST, 'needs a screen');
test.skip(({ ui }) => ui !== 'glass', 'does not depend on the interface');

async function launch(world: World, link: string, ...more: string[]): Promise<ElectronApplication> {
  return _electron.launch({
    executablePath: PROGRAM,
    args: [SHELL, `--link=${link}`, `--data=${join(world.folder, 'window')}`, ...more],
  });
}

/** How the window's program ends, without anything watching it. */
const run = (world: World, argument: string) =>
  new Promise<number | null>((resolve) =>
    spawn(PROGRAM, [SHELL, argument, `--data=${join(world.folder, 'window')}`], { stdio: 'ignore' }).on('exit', resolve),
  );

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
    ['close', 'onAsked', 'platform', 'setClosing', 'setColours', 'setTray', 'show'].sort(),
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
  const server = createServer((request, response) => {
    seen.push(request.url!);
    response.setHeader('content-type', 'application/json').end('{"app":"something-else"}');
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  const { port } = server.address() as { port: number };
  const app = await launch(world, `http://127.0.0.1:${port}/#code=secret`);
  await expect.poll(() => seen).toEqual(['/api/v1/health']);
  expect(app.windows()).toHaveLength(0);
  await app.evaluate(({ app: shell }) => shell.exit()).catch(() => undefined);
  server.close();
});
