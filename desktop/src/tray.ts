import { app, Menu, nativeImage, Tray } from 'electron';
import { join } from 'node:path';
import type { TrayWords } from './bridge';
import { NAME } from './name';
import { menuLabel } from './rules';

const WORDS: TrayWords = {
  show: 'Show window',
  fetch: 'Fetch all projects',
  fetchUnavailable: 'Checking repository status',
  quit: 'Quit',
  state: '',
  waiting: 0,
  rows: [],
};

interface Actions {
  show: () => void;
  pick: (id: number) => void;
  fetch: () => void;
  quit: () => void;
}

/** The sign next to the clock. Where a desktop has none, nothing happens. */
export class TrayIcon {
  private readonly tray: Tray | null = null;
  private menuKey = '';
  private state?: string;
  private waiting?: number;
  private open = false;
  private pending: TrayWords | null = null;

  constructor(private readonly actions: Actions) {
    try {
      const size = process.platform === 'darwin' ? 18 : process.platform === 'win32' ? 16 : 22;
      const picture = nativeImage.createFromPath(join(__dirname, '../assets/icon.png'));
      this.tray = new Tray(picture.resize({ width: size, height: size, quality: 'best' }));
      this.tray.on('click', actions.show);
      this.say(WORDS);
    } catch (error) {
      console.warn('no tray:', error);
    }
  }

  say(words: TrayWords) {
    if (!this.tray) return;
    if (this.open) {
      this.pending = words;
      return;
    }
    if (words.state !== this.state) {
      this.state = words.state;
      this.tray.setToolTip([NAME, words.state].filter(Boolean).join('\n'));
    }
    if (words.waiting !== this.waiting) {
      this.waiting = words.waiting;
      app.setBadgeCount(words.waiting);
    }
    // A changed hint or badge alone must not close the menu.
    const { state, waiting: _, ...labels } = words;
    const next = JSON.stringify([labels, words.rows.length ? '' : state]);
    if (next === this.menuKey) return;
    const { show, fetch, quit, pick } = this.actions;
    const labelOf = (text: string) => menuLabel(text, process.platform);
    const fetchLabel = words.fetchUnavailable && process.platform !== 'darwin'
      ? `${words.fetch} · ${words.fetchUnavailable}` : words.fetch;
    const items: Electron.MenuItemConstructorOptions[] = words.rows.map(({ label, id }) =>
      id === null ? { label: labelOf(label), enabled: false } : { label: labelOf(label), click: () => pick(id) },
    );
    if (!items.length && words.state) items.push({ label: labelOf(words.state), enabled: false });
    if (items.length) items.push({ type: 'separator' });
    items.push(
      { label: labelOf(words.show), click: show },
      { label: labelOf(fetchLabel), enabled: !words.fetchUnavailable, toolTip: words.fetchUnavailable, click: fetch },
      { type: 'separator' },
      { label: labelOf(words.quit), click: quit },
    );
    const menu = Menu.buildFromTemplate(items);
    // Replacing an open menu dismisses it. Some Linux desktops report when it is open.
    if (process.platform === 'linux') {
      menu.on('menu-will-show', () => { this.open = true; });
      menu.on('menu-will-close', () => {
        setImmediate(() => {
          this.open = false;
          const pending = this.pending;
          this.pending = null;
          if (pending) this.say(pending);
        });
      });
    }
    this.tray.setContextMenu(menu);
    this.menuKey = next;
  }
}
