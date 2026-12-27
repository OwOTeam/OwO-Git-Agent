import type { SyncKind } from '../api/transfers';

export interface Notice {
  id: number;
  /**
   * `ok`: what was asked for is done. `info`: nothing was done, or it has only begun.
   * `attention`: something has to be decided. The colours are in `parts/results.ts`.
   */
  tone: 'ok' | 'info' | 'attention' | 'problem';
  title: string;
  /** Below the title, in small letters: which project, how much, how long. */
  note?: string;
  /** A sentence or two about what it means. */
  text?: string;
  detail?: string;
  /** What to know before pressing the button. */
  foot?: string;
  action?: { label: string; sync?: { project: string; kind: SyncKind }; run: () => void };
  /** Waits until it was read, as problems always do. */
  stays?: boolean;
  /** Its details are unfolded. */
  open?: boolean;
  /** It is not shown any more and only holds its place for those below it. */
  gone?: boolean;
}

/** So many are shown at once. */
const MOST = 3;
/** The same with places that are only held, so that new ones do not end up below the window. */
const ROWS = 4;

/** Milliseconds until it goes away by itself. Problems may need to be read twice, so they stay. */
export function timeFor({ tone, stays, action, text }: Notice): number | null {
  if (tone === 'problem' || stays) return null;
  return action || text ? 12_000 : 4_000;
}

/** Nothing below it moves up: somebody may be about to press a button there. */
export function without(all: Notice[], id: number): Notice[] {
  const left = all.map((one) => (one.id === id ? { ...one, gone: true } : one));
  return left.slice(0, left.findLastIndex((one) => !one.gone) + 1);
}

/** Comes below the others, for the same reason. The same message again takes the place of the first. */
export function withNew(all: Notice[], next: Notice): Notice[] {
  const same = all.findIndex((one) => !one.gone && one.title === next.title && one.note === next.note);
  if (same >= 0) return all.with(same, next);
  const shown = all.filter((one) => !one.gone);
  const left = shown.length < MOST ? all : without(all, shown[0]!.id);
  return [...(left.length < ROWS ? left : left.filter((one) => !one.gone)), next];
}
