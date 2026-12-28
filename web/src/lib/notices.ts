import { useLayoutEffect, useRef } from 'react';
import type { SyncKind } from '../api/transfers';
import type { Program } from '../api/types';
import { useTopWindow } from './windows';

export interface Notice {
  id: number;
  shownAt?: number;
  /**
   * `ok`: what was asked for is done. `info`: nothing was done, or it has only begun.
   * `attention`: something has to be decided. The colours are in `parts/results.ts`.
   */
  tone: 'ok' | 'info' | 'attention' | 'problem';
  title: string;
  /** The names at the time of the failure, even if another project is open by now. */
  project?: string;
  operation?: string;
  /** For the two states of one switch. */
  replace?: string;
  /** Below the title, in small letters: which project, how much, how long. */
  note?: string;
  /** A sentence or two about what it means. */
  text?: string;
  detail?: string;
  /** What to know before pressing the button. */
  foot?: string;
  action?: { label: string; retry?: boolean; sync?: { project: string; kind: SyncKind }; run: () => void };
  /** The service sends the system notification. This one offers the two answers. */
  reserve?: { agent: Program; reset: string };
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
  if (action || text) return 12_000;
  return tone === 'ok' ? 2_000 : 4_000;
}

/** Replacement keeps its old row, so the newest message need not be the last one. */
export const latestNotice = (all: Notice[]) => Math.max(0, ...all.map(({ id }) => id));

/** Take the cutoff once when the window opens, including replacements in older rows. */
export function noticeCutoff(all: Notice[], now = performance.now()) {
  return latestNotice(all.filter(({ shownAt }) => shownAt === undefined || now - shownAt > 1000));
}

/** Hide older messages until the window closes. A nested window has its own starting point. */
export function useWindowNotices(all: Notice[]): Notice[] {
  const top = useTopWindow();
  const cutoffs = useRef(new WeakMap<HTMLDialogElement, number>());
  useLayoutEffect(() => {
    if (top && !cutoffs.current.has(top)) cutoffs.current.set(top, noticeCutoff(all));
  }, [all, top]);
  if (!top) return all;
  const after = cutoffs.current.get(top) ?? noticeCutoff(all);
  return all.filter(({ id }) => id > after);
}

/** Nothing below it moves up: somebody may be about to press a button there. */
export function without(all: Notice[], id: number): Notice[] {
  const left = all.map((one) => (one.id === id ? { ...one, gone: true } : one));
  return left.slice(0, left.findLastIndex((one) => !one.gone) + 1);
}

/** Comes below the others, for the same reason. The same message again takes the place of the first. */
export function withNew(all: Notice[], next: Notice): Notice[] {
  if (next.tone === 'problem' && next.project && next.operation) {
    next = { ...next, note: [next.project, next.operation, next.note].filter(Boolean).join(' · ') };
  }
  const same = all.findIndex(
    (one) => !one.gone && (next.replace
      ? one.replace === next.replace
      : !one.replace && one.title === next.title && one.note === next.note),
  );
  if (same >= 0) return all.with(same, next);
  const shown = all.filter((one) => !one.gone);
  const left = shown.length < MOST ? all : without(all, shown[0]!.id);
  return [...(left.length < ROWS ? left : left.filter((one) => !one.gone)), next];
}
