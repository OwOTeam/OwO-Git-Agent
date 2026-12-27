import { hasCommandKey } from '../lib/platform';
import { listIsOpen, windowInPage } from '../lib/windows';
import type { FindEntry, FindStore } from './find';

const WAIT_MS = 10_000;
const MODIFIERS = new Set([
  'Alt', 'AltGraph', 'Control', 'Meta', 'Shift', 'OS', 'Fn', 'FnLock',
  'Hyper', 'Super', 'Symbol', 'SymbolLock', 'CapsLock', 'NumLock', 'ScrollLock',
]);

export function hasCoveringSheet() {
  return !windowInPage() && document.querySelector('dialog:modal, [aria-modal="true"]:not([hidden])') !== null;
}

/** One wish per provider, tied to the content and window that were loading. */
export class PendingFind {
  private wish: { entry: FindEntry; dialog: HTMLDialogElement | null; until: number } | null = null;

  remember(entry: FindEntry, dialog: HTMLDialogElement | null, now: number) {
    this.wish = { entry, dialog, until: now + WAIT_MS };
  }

  cancel() {
    this.wish = null;
  }

  cancelForKey(key: string) {
    if (!MODIFIERS.has(key)) this.cancel();
  }

  resolve(dialog: HTMLDialogElement | null, now: number, find: (slot: string) => FindEntry | null) {
    const wish = this.wish;
    if (!wish) return null;
    const entry = dialog === wish.dialog && now < wish.until ? find(wish.entry.slot) : null;
    if (!entry || entry.waiting !== wish.entry.waiting || entry.requestKey !== wish.entry.requestKey) {
      this.cancel();
      return null;
    }
    return entry;
  }

  get active() {
    return this.wish !== null;
  }
}

function isLoading(entry: FindEntry) {
  const content = entry.getElement();
  return !content || content.querySelector('[data-find-loading]') !== null;
}

export function listenForFind(store: FindStore, trigger: (entry: FindEntry) => void) {
  const pending = new PendingFind();
  let expires: ReturnType<typeof setTimeout>;
  let frame = 0;
  const observer = new MutationObserver(schedule);

  function stopWatching() {
    observer.disconnect();
    clearTimeout(expires);
    cancelAnimationFrame(frame);
    frame = 0;
  }

  function cancel() {
    pending.cancel();
    stopWatching();
  }

  function schedule() {
    if (!pending.active || frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      const top = windowInPage();
      if (hasCoveringSheet() || (top && !top.open) || listIsOpen()) return cancel();
      const owner = pending.resolve(top, performance.now(), (slot) => store.winner(top, slot, true));
      if (!owner) return stopWatching();
      if (isLoading(owner)) return;
      const entry = store.winnerForSlot(owner.slot, top);
      if (!entry || isLoading(entry)) return;
      // The editor can appear in the DOM before its effect registers the search panel.
      if (entry === owner && owner.getElement()?.querySelector('.code-editor')) return;
      cancel();
      if (entry.kind !== 'none') trigger(entry);
    });
  }

  const unsubscribe = store.subscribe(schedule);
  const onAnyKey = (event: KeyboardEvent) => {
    if (!pending.active) return;
    pending.cancelForKey(event.key);
    if (!pending.active) stopWatching();
  };

  // Bubble phase so CodeMirror handles Mod-f inside its shadow root first.
  const onKey = (event: KeyboardEvent) => {
    if (event.defaultPrevented || event.isComposing) return;
    const target = event.target instanceof Element ? event.target : null;
    if (target?.closest('.xterm')) return;

    if (event.key === 'F3' && !event.ctrlKey && !event.metaKey && !event.altKey) {
      if (target?.closest('.code-editor, .cm-editor') || hasCoveringSheet()) return;
      const top = windowInPage();
      const active = store.activeOpen(top);
      if (!active) return;
      event.preventDefault();
      store.getHooks(top, active.entry.slot)?.step(event.shiftKey ? -1 : 1);
      return;
    }

    if (event.key.toLowerCase() !== 'f' || !hasCommandKey(event) || event.shiftKey || event.altKey) return;
    if (listIsOpen() || hasCoveringSheet()) return;
    const top = windowInPage();
    const winner = store.winner(top, undefined, true);
    if (!winner) return;
    if (winner.kind !== 'none') event.preventDefault();
    if (winner.kind !== 'none' && isLoading(winner)) {
      pending.remember(winner, top, performance.now());
      observer.observe(document.body, {
        childList: true,
        subtree: true,
        attributes: true,
        attributeFilter: ['class', 'hidden', 'inert', 'open', 'aria-hidden', 'aria-selected', 'aria-modal'],
      });
      expires = setTimeout(cancel, WAIT_MS);
      schedule();
      return;
    }
    trigger(winner);
  };

  addEventListener('keydown', onAnyKey, true);
  addEventListener('keydown', onKey);
  addEventListener('pointerdown', cancel, true);
  addEventListener('click', cancel, true);
  addEventListener('close', cancel, true);
  const exits = ['blur', 'popstate', 'hashchange', 'pagehide'];
  for (const event of exits) addEventListener(event, cancel);
  return () => {
    cancel();
    unsubscribe();
    removeEventListener('keydown', onAnyKey, true);
    removeEventListener('keydown', onKey);
    removeEventListener('pointerdown', cancel, true);
    removeEventListener('click', cancel, true);
    removeEventListener('close', cancel, true);
    for (const event of exits) removeEventListener(event, cancel);
  };
}
