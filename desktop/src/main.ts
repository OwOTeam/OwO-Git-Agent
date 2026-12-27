/**
 * The window of OwO! Git Agent. The program `owo-git-agent` runs the service
 * and starts this shell with a link to it. Everything the user sees is a page
 * of the service; the shell only adds what a page cannot do.
 */
import { app, dialog, ipcMain, type BrowserWindow, type WebFrameMain } from 'electron';
import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { stat } from 'node:fs/promises';
import type { Asked, Closing, TrayWords } from './bridge';
import { CHANNELS } from './bridge';
import { load, wordsFor } from './load';
import { setMenu } from './menu';
import { NAME } from './name';
import { argument, HOST, isColour, isOurs, oneLine, originOf, programsNear, projectOf, startFolder } from './rules';
import { TrayIcon } from './tray';
import { BAR, createWindow } from './window';

const link = argument('link', process.argv);
const folder = argument('data', process.argv);
/** Only the icon next to the clock, as at the start of the system. */
const inTray = process.argv.includes('--in-tray');
/** Closes the window that is open, because its program is being replaced. */
const leave = process.argv.includes('--leave');
/** How this ends if there was one. The program knows it too (`desktop.rs`). */
const TOLD = 3;
/** A page that works answers at once. */
const HEARS = 3_000;
/** By this, the taskbar of Windows knows which windows and pins belong together. */
const APP_ID = 'team.owo.git-agent';
/** The installed program this window belongs to. */
const near = programsNear(process.execPath, process.platform).find((place) => existsSync(place));
const program = argument('program', process.argv) ?? near;
// Before anything else: it decides which other window counts as the same one.
if (folder) app.setPath('userData', folder);
if (process.platform === 'win32') app.setAppUserModelId(APP_ID);
// Chromium loads things by itself, dictionaries for example. The window needs
// nothing but the service, so it cannot find any other computer.
app.commandLine.appendSwitch('host-resolver-rules', `MAP * ~NOTFOUND, EXCLUDE ${HOST}`);

const WAYLAND = process.platform === 'linux' && Boolean(process.env.WAYLAND_DISPLAY);

let window: BrowserWindow | null = null;
let tray: TrayIcon | null = null;
let closing: Closing | null = null;
let quitting = false;
/** The page does not answer any more, or is not there. */
let hung = false;
/** Runs out if the page does not take care of leaving. */
let unheard: NodeJS.Timeout | undefined;
/** One window to pick a folder is enough. This is its answer. */
let choosing: Promise<string | null> | null = null;

if (!link && !leave && program) {
  startThroughProgram(program);
} else if (!app.requestSingleInstanceLock({ link, inTray, leave })) {
  app.exit(leave ? TOLD : 0);
} else if (leave) {
  app.exit(0);
} else {
  app.on('second-instance', (_event, _args, _folder, data) => {
    const wanted = data as { link?: unknown; inTray?: unknown; leave?: unknown };
    if (wanted.leave) return quit();
    if (wanted.inTray) return;
    show();
    const project = typeof wanted.link === 'string' ? projectOf(wanted.link) : null;
    if (project) ask({ type: 'open', project });
  });
  void app.whenReady().then(start).catch(fail);
}

async function start() {
  const origin = link && originOf(link);
  if (!origin) throw new Error('Please start "owo-git-agent" instead. It opens this window.');
  await checkService(origin);
  setMenu(leaveAll);
  tray = new TrayIcon({ show, fetch: () => ask({ type: 'fetch' }), quit: leaveAll });
  window = createWindow(origin, inTray);
  pinProgram(window);
  window.on('close', (event) => {
    if (quitting) return;
    if (isBroken()) return quit();
    event.preventDefault();
    if (closing === 'quit') return leaveAll();
    if (closing) return close(closing);
    show();
    ask({ type: 'closing' });
  });
  window.on('unresponsive', () => (hung = true));
  window.on('responsive', () => (hung = false));
  window.on('closed', () => (window = null));
  listen(origin);
  await bring(window, link);
  keepLoaded(window, origin);
}

/** Loads the page, and asks if that does not work. An empty window would say nothing. */
async function bring(shown: BrowserWindow, address: string): Promise<void> {
  hung = true;
  try {
    await load(shown, address);
    hung = false;
  } catch (error) {
    const { title, text, again, quit: leaving } = wordsFor(app.getLocale());
    const { response } = await dialog.showMessageBox({
      type: 'error',
      title: NAME,
      message: title,
      detail: `${text}\n\n${(error as Error).message}`,
      buttons: [again, leaving],
      defaultId: 0,
      cancelId: 1,
    });
    return response === 0 ? bring(shown, address) : app.exit(1);
  }
}

/** Loading it again can be broken off, too. */
function keepLoaded(shown: BrowserWindow, origin: string) {
  let busy = false;
  shown.webContents.on('did-fail-load', (_event, _code, name, address, isPage) => {
    if (busy || !isPage || name === 'ERR_ABORTED' || !isOurs(address, origin)) return;
    busy = true;
    void bring(shown, address).finally(() => (busy = false));
  });
}

/** Opened by the system itself, from a pin in the taskbar or the Dock: the program knows how to begin. */
function startThroughProgram(known: string) {
  // Not in this folder: Windows could not replace it as long as the program is there.
  spawn(known, ['open'], { cwd: app.getPath('home'), detached: true, stdio: 'ignore', windowsHide: true }).unref();
  app.exit(0);
}

/** A pin in the taskbar of Windows then starts the program at once, not this file. */
function pinProgram(shown: BrowserWindow) {
  if (process.platform !== 'win32' || !near) return;
  shown.setAppDetails({
    appId: APP_ID,
    appIconPath: process.execPath,
    appIconIndex: 0,
    relaunchCommand: `"${near}" open`,
    relaunchDisplayName: NAME,
  });
}

/** Another program could listen on the port. It must not get the sign-in code. */
async function checkService(origin: string) {
  const answer = await fetch(`${origin}/api/v1/health`, { signal: AbortSignal.timeout(5000), redirect: 'error' });
  const { app: name } = (await answer.json()) as { app?: unknown };
  if (name !== 'owo-git-agent') throw new Error(`Another program answers at ${origin}.`);
}

function fail(error: unknown) {
  const detail = error instanceof Error ? error.message : String(error);
  void dialog
    .showMessageBox({ type: 'error', title: NAME, message: NAME, detail })
    .finally(() => app.exit(1));
}

function listen(origin: string) {
  /** Only the page itself, not something it might have embedded. */
  const isPage = (frame: WebFrameMain | null) =>
    frame !== null && frame === window?.webContents.mainFrame && isOurs(frame.url, origin);
  const on = (channel: string, run: (value: unknown) => void) =>
    ipcMain.on(channel, ({ senderFrame }, value: unknown) => {
      if (isPage(senderFrame)) run(value);
    });
  on(CHANNELS.colours, (value) => {
    const { background, symbols } = (value ?? {}) as Record<string, unknown>;
    if (process.platform === 'darwin' || !isColour(background) || !isColour(symbols)) return;
    window?.setTitleBarOverlay({ color: background, symbolColor: symbols, height: BAR });
  });
  on(CHANNELS.tray, (value) => {
    const words = (value ?? {}) as Partial<Record<keyof TrayWords, unknown>>;
    const [show, fetch, quit, state] = [words.show, words.fetch, words.quit, words.state].map(oneLine);
    const count = typeof words.waiting === 'number' ? Math.max(0, Math.trunc(words.waiting)) : 0;
    const fetchUnavailable = oneLine(words.fetchUnavailable) || undefined;
    if (show && fetch && quit) tray?.say({ show, fetch, fetchUnavailable, quit, state: state ?? '', waiting: count });
  });
  on(CHANNELS.closing, (value) => (closing = value === 'tray' || value === 'quit' ? value : null));
  on(CHANNELS.close, (value) => {
    if (value === 'tray' || value === 'quit') close(value);
  });
  on(CHANNELS.heard, () => clearTimeout(unheard));
  on(CHANNELS.show, show);
  ipcMain.handle(CHANNELS.folder, ({ senderFrame }, typed: unknown) => (isPage(senderFrame) ? chooseFolder(typed) : null));
}

/** The user picks a folder in the window of the system. The page learns its path, and nothing about any other. */
function chooseFolder(typed: unknown): Promise<string | null> {
  // The page may have been loaded again since it was opened. It gets the answer, too.
  choosing ??= askForFolder(typed).finally(() => (choosing = null));
  return choosing;
}

async function askForFolder(typed: unknown): Promise<string | null> {
  const defaultPath = await startFolder(typed, app.getPath('home'), isFolder);
  if (!window) return null;
  // The second one is for macOS, where a new folder cannot be made there otherwise.
  const { canceled, filePaths } = await dialog.showOpenDialog(window, { defaultPath, properties: ['openDirectory', 'createDirectory'] });
  return canceled ? null : (filePaths[0] ?? null);
}

/** What is gone, or not for this user, is no place to begin. */
const isFolder = (path: string) =>
  stat(path).then(
    (found) => found.isDirectory(),
    () => false,
  );

const ask = (asked: Asked) => window?.webContents.send(CHANNELS.asked, asked);

function close(how: Closing) {
  if (how === 'quit') quit();
  else if (process.platform === 'darwin') app.hide();
  else window?.hide();
}

function show() {
  if (!window) return;
  if (window.isMinimized()) window.restore();
  // Wayland does not say that a window is minimized, and showing it again does
  // nothing. A window that was hidden always comes to the front.
  if (WAYLAND && window.isVisible() && !window.isFocused()) window.hide();
  window.show();
  window.focus();
}

/** Such a page cannot be asked, and must not keep the window open. */
function isBroken() {
  const page = window?.webContents;
  const origin = link && originOf(link);
  return !page || !origin || hung || page.isCrashed() || !isOurs(page.getURL(), origin);
}

/**
 * The user leaves the program. The service ends with the window, but only the
 * page is signed in to it, and only the page can ask in the words of the user.
 */
function leaveAll() {
  if (isBroken()) return quit();
  ask({ type: 'quit' });
  clearTimeout(unheard);
  unheard = setTimeout(quit, HEARS);
}

/** Closes the window alone. The service goes on. */
function quit() {
  quitting = true;
  app.quit();
}

app.on('before-quit', () => (quitting = true));
app.on('activate', show);
app.on('window-all-closed', () => app.quit());
