import { BrowserWindow, screen, session, shell } from 'electron';
import { join } from 'node:path';
import { recall, remember } from './memory';
import { NAME } from './name';
import { isOurs, mayOpenOutside, placeOf, SMALLEST } from './rules';

/** As high as the strip in the page (`--titlebar`). */
export const BAR = 36;
const ALLOWED = ['notifications', 'clipboard-sanitized-write', 'clipboard-read', 'fullscreen'];

/** The window with the interface, which may only show pages of the service. */
export function createWindow(origin: string, hidden: boolean): BrowserWindow {
  const { window: before = {} } = recall();
  const wayland = process.platform === 'linux' && Boolean(process.env.WAYLAND_DISPLAY);
  // Wayland does not tell a window where it is, and does not let it choose.
  const { x, y, ...size } = placeOf(before, screen.getAllDisplays().map((display) => display.workArea));
  const mac = process.platform === 'darwin';
  // `spellcheck: false` below only hides the marks. Without this, Chromium
  // still downloads a dictionary as soon as there is a window.
  session.defaultSession.setSpellCheckerEnabled(false);
  const window = new BrowserWindow({
    ...size,
    ...(wayland || x === undefined || y === undefined ? {} : { x, y }),
    minWidth: SMALLEST.width,
    minHeight: SMALLEST.height,
    show: false,
    title: NAME,
    icon: mac ? undefined : join(__dirname, '../assets/icon.png'),
    // The page draws the bar. The buttons on it belong to the system, so they
    // also work while a question covers the page, and stand where they do in
    // other windows.
    titleBarStyle: mac ? 'hiddenInset' : 'hidden',
    titleBarOverlay: { color: '#f3f4f6', symbolColor: '#1c1c1e', height: BAR },
    webPreferences: {
      preload: join(__dirname, 'preload.js'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      webviewTag: false,
      spellcheck: false,
    },
  });
  if (hidden) {
    // Maximizing would show it.
    if (before.maximized) window.once('show', () => window.maximize());
  } else {
    if (before.maximized) window.maximize();
    window.once('ready-to-show', () => window.show());
  }
  keepPlace(window);
  keepInside(window, origin);
  return window;
}

function keepPlace(window: BrowserWindow) {
  let timer: NodeJS.Timeout | undefined;
  const save = () => {
    clearTimeout(timer);
    if (window.isDestroyed() || window.isMinimized()) return;
    remember({ window: { ...window.getNormalBounds(), maximized: window.isMaximized() } });
  };
  const soon = () => {
    clearTimeout(timer);
    timer = setTimeout(save, 500);
  };
  for (const event of ['resize', 'move', 'maximize', 'unmaximize'] as const) window.on(event as 'resize', soon);
  window.on('close', save);
}

/** What a page may do is decided here, not by the page. */
function keepInside(window: BrowserWindow, origin: string) {
  const outside = (address: string) => {
    if (mayOpenOutside(address)) void shell.openExternal(address);
  };
  const { webContents } = window;
  webContents.setWindowOpenHandler(({ url }) => {
    outside(url);
    return { action: 'deny' };
  });
  const stay = (event: Electron.Event, address: string) => {
    if (isOurs(address, origin)) return;
    event.preventDefault();
    outside(address);
  };
  webContents.on('will-navigate', (event) => stay(event, event.url));
  webContents.on('will-redirect', (event) => stay(event, event.url));
  webContents.on('will-attach-webview', (event) => event.preventDefault());
  const ours = (address: string | undefined, permission: string) =>
    ALLOWED.includes(permission) && address !== undefined && isOurs(address, origin);
  session.defaultSession.setPermissionRequestHandler((contents, permission, answer) =>
    answer(ours(contents.getURL(), permission)),
  );
  session.defaultSession.setPermissionCheckHandler((contents, permission, asking) =>
    ours(contents?.getURL() || asking, permission),
  );
}
