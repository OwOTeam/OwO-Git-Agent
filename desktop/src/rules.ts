/** Decisions without any window, so that they can be tested. */
import { dirname, isAbsolute, posix, resolve, win32 } from 'node:path';
import type { TrayWords } from './bridge';

/** The service listens on this computer only. */
export const HOST = '127.0.0.1';
const COLOUR = /^#[0-9a-f]{6}([0-9a-f]{2})?$/i;
const LONGEST = 200;

/** Address of the service, from the link the program was started with. `null` if it is anything else. */
export function originOf(link: string): string | null {
  const url = parse(link);
  if (!url || url.protocol !== 'http:' || url.hostname !== HOST || !url.port) return null;
  return url.username || url.password ? null : url.origin;
}

/** The project a link asks for. */
export function projectOf(link: string): string | null {
  const project = new URLSearchParams(parse(link)?.hash.slice(1)).get('project');
  return project && /^[0-9a-f]{1,64}$/.test(project) ? project : null;
}

/** Pages of the service stay in the window. */
export const isOurs = (address: string, origin: string) => parse(address)?.origin === origin;

/** Links that a browser or a mail program may open. Everything else could start a program. */
export function mayOpenOutside(address: string): boolean {
  const url = parse(address);
  return url !== null && ['https:', 'http:', 'mailto:'].includes(url.protocol);
}

function parse(address: string): URL | null {
  try {
    return new URL(address);
  } catch {
    return null;
  }
}

/** Reads a value such as `--link=…` from the command line. */
export function argument(name: string, args: readonly string[]): string | null {
  const start = `--${name}=`;
  return args.find((arg) => arg.startsWith(start))?.slice(start.length) ?? null;
}

/**
 * Where the program can be, seen from the file of this window, best first. A pin
 * in the taskbar or the Dock remembers this file only, and starts it without a word.
 */
export function programsNear(own: string, platform: string): string[] {
  const { dirname, join } = platform === 'win32' ? win32 : posix;
  const from = (...way: string[]) => join(dirname(own), ...way);
  // The first one opens no window of a console.
  if (platform === 'win32') return [from('..', 'owo-git-agent-start.exe'), from('..', 'owo-git-agent.exe')];
  // This bundle lies in `Contents/Resources/window` of the installed one.
  if (platform === 'darwin') return [from('..', '..', '..', '..', '..', 'MacOS', 'owo-git-agent')];
  return [from('..', '..', 'bin', 'owo-git-agent')];
}

export const isColour = (value: unknown): value is string => typeof value === 'string' && COLOUR.test(value);

/** One short line, whatever the page sent. */
export function oneLine(value: unknown): string {
  if (typeof value !== 'string') return '';
  // Keep the left-to-right marks around names, never overrides or unpaired surrogates.
  return value.replace(/[\u061c\u200f\u202a-\u202e\u2066-\u206f]/gu, '')
    .replace(/[\s\p{Cc}]+/gu, ' ').trim().slice(0, LONGEST).replace(/\p{Cs}/gu, '');
}

/** Windows and Linux use a single ampersand to mark a menu shortcut. */
export const menuLabel = (label: string, platform: string) => platform === 'darwin' ? label : label.replaceAll('&', '&&');

const MOST_ROWS = 32;

export function trayWords(value: unknown): TrayWords | null {
  if (!value || typeof value !== 'object') return null;
  const words = value as Partial<Record<keyof TrayWords, unknown>>;
  const [show, fetch, quit] = [words.show, words.fetch, words.quit].map(oneLine);
  if (!show || !fetch || !quit) return null;
  const waiting = typeof words.waiting === 'number' && Number.isSafeInteger(words.waiting) ? Math.max(0, words.waiting) : 0;
  const rows: TrayWords['rows'] = [];
  if (Array.isArray(words.rows)) {
    for (const row of words.rows.slice(0, MOST_ROWS)) {
      if (!row || typeof row !== 'object' || Array.isArray(row)) continue;
      const { id } = row;
      if (id !== null && (!Number.isSafeInteger(id) || id < 0)) continue;
      const label = oneLine(row.label);
      if (label) rows.push({ label, id });
    }
  }
  return { show, fetch, quit, fetchUnavailable: oneLine(words.fetchUnavailable) || undefined, state: oneLine(words.state), waiting, rows };
}

/**
 * Where to begin when the user picks a folder: at the one in the field, or the
 * nearest one above it that exists. `undefined` leaves it to the system.
 */
export async function startFolder(
  typed: unknown,
  home: string,
  isFolder: (path: string) => Promise<boolean>,
  patience = 1000,
): Promise<string | undefined> {
  if (typeof typed !== 'string') return undefined;
  const path = typed.trim().replace(/^~(?=$|[\\/])/, () => home);
  // Only looking at a folder of another computer would sign the user in there.
  if (!isAbsolute(path) || /^[\\/]{2}/.test(path)) return undefined;
  const nearest = async () => {
    for (let folder = resolve(path); dirname(folder) !== folder; folder = dirname(folder)) {
      if (await isFolder(folder)) return folder;
    }
    return undefined;
  };
  // A network drive that is gone can take very long to say so.
  let stop = () => {};
  const late = new Promise<undefined>((done) => {
    const clock = setTimeout(() => done(undefined), patience);
    stop = () => clearTimeout(clock);
  });
  return Promise.race([nearest(), late]).finally(() => stop());
}

export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface Remembered extends Partial<Box> {
  maximized?: boolean;
}

export const SMALLEST = { width: 360, height: 420 };
const USUAL = { width: 1360, height: 860 };

/**
 * Where the window was. A place is used only if enough of it is on a screen
 * that is still there; otherwise the system chooses one.
 */
export function placeOf(remembered: Remembered, screens: readonly Box[]): Partial<Box> & { width: number; height: number } {
  const size = (wanted: unknown, lowest: number, usual: number) =>
    typeof wanted === 'number' && Number.isFinite(wanted) ? Math.max(lowest, Math.round(wanted)) : usual;
  const width = size(remembered.width, SMALLEST.width, USUAL.width);
  const height = size(remembered.height, SMALLEST.height, USUAL.height);
  const { x, y } = remembered;
  if (typeof x !== 'number' || typeof y !== 'number') return { width, height };
  const seen = screens.some((screen) => {
    const across = Math.min(x + width, screen.x + screen.width) - Math.max(x, screen.x);
    // The title bar has to be reachable.
    return across >= 120 && y >= screen.y - 8 && y <= screen.y + screen.height - 60;
  });
  return seen ? { x: Math.round(x), y: Math.round(y), width, height } : { width, height };
}
