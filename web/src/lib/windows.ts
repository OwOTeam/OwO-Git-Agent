import { useSyncExternalStore } from 'react';

/** Windows that block what is behind them, the uppermost last. */
let open: HTMLDialogElement[] = [];
const listeners = new Set<() => void>();
const change = (next: HTMLDialogElement[]) => {
  open = next;
  for (const listener of listeners) listener();
};

/** Where the page begins: below the strip of a window of its own, or at the top. */
export const pageTop = () => document.getElementById('root')!.getBoundingClientRect().top;

/** Lower than any single bar of the two interfaces. */
const BAR = 60;

/**
 * Where the content can be seen: below the strip of the window and all bars.
 * In one interface they float over the content (`data-bars`), in the other one
 * the content comes after them (`data-content`).
 */
export function contentTop(): number {
  const bars = document.querySelector('[data-bars]')?.getBoundingClientRect().bottom ?? 0;
  const content = document.querySelector('[data-content]')?.getBoundingClientRect().top ?? 0;
  return Math.round(Math.max(pageTop() + BAR, bars, content));
}

/**
 * A menu or the list of a select field is open. The next click or Escape only
 * closes that. The picture of one that goes away (`lib/grow.ts`) does not count.
 */
export const listIsOpen = () =>
  document.querySelector(':is(.context-menu, .pick-list):popover-open:not([data-leaving])') !== null ||
  // Only browsers that know `:open` let the page draw such a list.
  (CSS.supports('selector(:open)') && document.querySelector('select:open') !== null);

/** Something is open that a window which comes up by itself must not cover. In one interface the panels at the side are no dialogs of the browser. */
export const isCovered = () => document.querySelector('dialog[open], [aria-modal=true]:not([hidden])') !== null || listIsOpen();

const below = new Set<() => void>();

/** Tells what has to stay below the bars that one of them came or has another height. */
export const barsChanged = () => below.forEach((tell) => tell());

export function onBarsChanged(tell: () => void): () => void {
  below.add(tell);
  return () => void below.delete(tell);
}

/** The `ref` of an element with `data-content`: the bars above it take their height from its own. */
export function endsBars(content: HTMLElement | null) {
  if (!content) return;
  const watch = new ResizeObserver(barsChanged);
  watch.observe(content);
  return () => watch.disconnect();
}

/** A panel that blocks the page without using a native dialog. */
export const openPanel = () => document.querySelector<HTMLElement>('[aria-modal=true]:not(dialog, [hidden])');

/** Shows a dialog above everything else. The answer closes it again. */
export function showWindow(dialog: HTMLDialogElement): () => void {
  if (!dialog.open) dialog.showModal();
  change([...open.filter((one) => one !== dialog), dialog]);
  return () => {
    dialog.close();
    change(open.filter((one) => one !== dialog));
  };
}

/**
 * Shows a popover above everything else. A window that closes at this very
 * moment has taken what is in it out of the page already. The browser would
 * fail then, and the whole page with it, although there is nothing to show.
 */
export function showOnTop(element: HTMLElement | null) {
  if (element?.isConnected) element.showPopover();
}

const listen = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

export const windowIsOpen = () => open.length > 0;

/** The window the user works in, or null if none is open. */
export const useTopWindow = () => useSyncExternalStore(listen, () => open.at(-1) ?? null);

/** The same at this very moment. A window that is just closing has left the page, but not the list yet. */
export const windowInPage = () => open.findLast((one) => one.isConnected) ?? null;
