import { useCallback, useSyncExternalStore } from 'react';
import type { Status } from '../api/types';
import { keepsText } from '../lib/unsaved';

interface Job {
  /** What has arrived so far. */
  text: string;
  stop: () => void;
}

/** What models are writing now, by what it is for. */
const jobs = new Map<string, Job>();
const views = new Set<() => void>();
const tell = () => views.forEach((redraw) => redraw());
const watch = (redraw: () => void) => {
  views.add(redraw);
  return () => void views.delete(redraw);
};
// Loading the page again would cut it off.
keepsText(() => jobs.size > 0);

/**
 * Something that a model writes. It belongs to the page and not to the view:
 * it goes on while another view or project is open, and whoever comes back
 * sees how far it is and can stop it. Only one at a time for each `key`.
 */
export function useWriter(key: string) {
  const job = useSyncExternalStore(watch, () => jobs.get(key));
  const start = useCallback(
    /** `write` also puts the result where it belongs, because the view may be gone by then. */
    async (write: (show: (text: string) => void, signal: AbortSignal) => Promise<void>) => {
      if (jobs.has(key)) return;
      const controller = new AbortController();
      const show = (text: string) => {
        jobs.set(key, { text, stop: () => controller.abort() });
        tell();
      };
      show('');
      try {
        await write(show, controller.signal);
      } finally {
        jobs.delete(key);
        tell();
      }
    },
    [key],
  );
  const stop = useCallback(() => jobs.get(key)?.stop(), [key]);
  return { writing: job !== undefined, text: job?.text ?? '', start, stop };
}

/** Merge messages belong to the pending merge, never to the next normal commit. */
interface MessageContext extends Pick<Status, 'head' | 'merge_title'> {
  operation: { kind: string } | null;
}

export const draftOf = (id: string, status: MessageContext) =>
  status.operation?.kind === 'merge' ? `owo-merge-${id}-${status.head}` : `owo-draft-${id}`;

export function draftText(key: string, status: MessageContext) {
  return localStorage.getItem(key) ?? status.merge_title ?? '';
}

export interface Original {
  before: string;
  written: string;
}

export const needsReview = (original: Original, current: string) => current !== original.written;

/** Survives switching views, just like the job. No old text goes into a notification callback. */
const originals = new Map<string, Original>();
export function rememberOriginal(key: string, original?: Original) {
  if (original) originals.set(key, original);
  else originals.delete(key);
  tell();
}

export function useOriginal(key: string) {
  return useSyncExternalStore(watch, () => originals.get(key));
}

export function clearDraft(key: string) {
  localStorage.removeItem(key);
  rememberOriginal(key);
}
