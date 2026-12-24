import { app } from 'electron';
import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import type { Remembered } from './rules';

/** What the shell itself has to know before there is a page. */
interface Memory {
  window?: Remembered;
  /** The program that starts the service and this window. */
  program?: string;
}

const file = () => join(app.getPath('userData'), 'shell.json');

export function recall(): Memory {
  try {
    const found: unknown = JSON.parse(readFileSync(file(), 'utf8'));
    return typeof found === 'object' && found !== null ? found : {};
  } catch {
    // Nothing yet, or damaged. The usual size is a good start.
    return {};
  }
}

export function remember(change: Memory) {
  const next = { ...recall(), ...change };
  try {
    mkdirSync(app.getPath('userData'), { recursive: true });
    writeFileSync(`${file()}.new`, JSON.stringify(next));
    renameSync(`${file()}.new`, file());
  } catch (error) {
    // The window works without it.
    console.warn('not remembered:', error);
  }
}
