import { app, Menu, nativeImage, Tray } from 'electron';
import { join } from 'node:path';
import type { TrayWords } from './bridge';
import { NAME } from './name';

const WORDS: TrayWords = {
  show: 'Show window',
  fetch: 'Fetch all projects',
  fetchUnavailable: 'Checking repository status',
  quit: 'Quit',
  state: '',
  waiting: 0,
};

interface Actions {
  show: () => void;
  fetch: () => void;
  quit: () => void;
}

/** The sign next to the clock. Where a desktop has none, nothing happens. */
export class TrayIcon {
  private readonly tray: Tray | null = null;
  private words = '';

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
    // Building the menu closes it, so only when something is different.
    const next = JSON.stringify(words);
    if (!this.tray || next === this.words) return;
    this.words = next;
    const { show, fetch, quit } = this.actions;
    const fetchLabel = words.fetchUnavailable && process.platform !== 'darwin'
      ? `${words.fetch} · ${words.fetchUnavailable}` : words.fetch;
    const items: Electron.MenuItemConstructorOptions[] = [
      { label: words.show, click: show },
      { label: fetchLabel, enabled: !words.fetchUnavailable, toolTip: words.fetchUnavailable, click: fetch },
      { type: 'separator' },
      { label: words.quit, click: quit },
    ];
    if (words.state) items.unshift({ label: words.state, enabled: false }, { type: 'separator' });
    this.tray.setContextMenu(Menu.buildFromTemplate(items));
    this.tray.setToolTip([NAME, words.state].filter(Boolean).join('\n'));
    // A number on the icon in the dock, where the system can show one.
    app.setBadgeCount(words.waiting);
  }
}
