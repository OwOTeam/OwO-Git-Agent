/**
 * What the page and the window tell each other. The page has the same types in
 * `web/src/lib/desktop.ts`. It is all the page can do: it cannot reach files,
 * programs or other windows. Of the folder that the user picks, it learns the
 * path and nothing else.
 */

/** Colours of the buttons that the window draws on top of the page. */
export interface BarColours {
  background: string;
  symbols: string;
}

/** Words for the tray, in the language of the interface. */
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

export type Asked =
  /** The user closed the window and has not said yet what that means. */
  | { type: 'closing' }
  /** The user wants to leave the program. The page asks if that would break something off, and ends the service. */
  | { type: 'quit' }
  | { type: 'fetch' }
  | { type: 'tray'; id: number }
  | { type: 'open'; project: string };

export type Closing = 'tray' | 'quit';

export const CHANNELS = {
  colours: 'owo:colours',
  tray: 'owo:tray',
  closing: 'owo:closing',
  close: 'owo:close',
  /** The page is taking care of `quit`. */
  heard: 'owo:heard',
  show: 'owo:show',
  asked: 'owo:asked',
  /** With the path in the field. The answer is the folder that was picked, or `null`. */
  folder: 'owo:folder',
} as const;
