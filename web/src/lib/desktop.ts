export interface TrayWords {
  /** A null id marks a heading. Other ids belong to the page alone. */
  rows: { label: string; id: number | null }[];
  show: string;
  fetch: string;
  fetchUnavailable?: string;
  quit: string;
  /** What waits, or that nothing does. Shown as a hint. */
  state: string;
  /** Projects that need a person. */
  waiting: number;
}

/**
 * The window of the desktop shell. In a browser there is none, and nothing of
 * this appears. The shell has the same names in `desktop/src/preload.ts`.
 */
export interface Desktop {
  platform: string;
  /** For the buttons that the window draws on top of the strip. */
  setColours: (colours: { background: string; symbols: string }) => void;
  setTray: (words: TrayWords) => void;
  /** What closing the window means from now on. `null` asks the next time. */
  setClosing: (closing: Closing | null) => void;
  close: (closing: Closing) => void;
  /** Says at once that `quit` is taken care of. An older window does not wait for it. */
  heard?: () => void;
  show: () => void;
  /** Opens the window of the system to pick a folder, beginning near `typed`. An older window cannot do it. */
  chooseFolder?: (typed: string) => Promise<string | null>;
  /** Returns the way to stop listening. */
  onAsked: (listen: (asked: Asked) => void) => () => void;
}

export type Closing = 'tray' | 'quit';
export type Asked = { type: 'closing' } | { type: 'quit' } | { type: 'fetch' } | { type: 'tray'; id: number } | { type: 'open'; project: string };

declare global {
  interface Window {
    owoDesktop?: Desktop;
  }
}

/** Tests without a page have no `window` either. */
export const desktop: Desktop | undefined = typeof window === 'undefined' ? undefined : window.owoDesktop;

// Styles make room for the strip before anything is drawn.
if (desktop) document.documentElement.dataset.desktop = desktop.platform;

/** Tells it outside of the window, but only if nobody is looking at it. What is `urgent` is told anyway. */
export function tellOutside(title: string, body = '', onClick?: () => void, urgent = false) {
  if (!desktop || (document.hasFocus() && !urgent)) return;
  const notification = new Notification(title, { body });
  notification.addEventListener('click', () => {
    desktop.show();
    onClick?.();
  });
}

/** Any colour of a style as `#rrggbb`, which is all the shell understands. */
export function toHex(colour: string): string {
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = 1;
  const pen = canvas.getContext('2d', { willReadFrequently: true })!;
  pen.fillStyle = colour;
  pen.fillRect(0, 0, 1, 1);
  const parts = [...pen.getImageData(0, 0, 1, 1).data].slice(0, 3);
  return `#${parts.map((part) => part.toString(16).padStart(2, '0')).join('')}`;
}
