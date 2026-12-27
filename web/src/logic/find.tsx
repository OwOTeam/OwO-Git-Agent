import { createContext, useCallback, useContext, useEffect, useRef, type ReactNode, type RefObject } from 'react';
import { useI18n } from '../i18n';
import { hasCommandKey } from '../lib/platform';
import { listIsOpen, windowInPage } from '../lib/windows';
import { useShell } from './shell';

export type FindKind = 'text' | 'editor' | 'none';

export interface FindOptions {
  /** Logical area owning a shared find bar (e.g. `file`, `changes`, `history`, `wiki`). */
  slot: string;
  /** Changes when a different file or commit is shown; keeps the bar and query alive. */
  fileKey?: string;
  kind?: FindKind;
  /** Higher wins within the same scope (editors and non-text media override wrappers). */
  priority?: number;
  /** Opens a built-in search panel when `kind === 'editor'`. */
  open?: () => boolean;
}

export interface FindEntry {
  id: number;
  slot: string;
  kind: FindKind;
  priority: number;
  fileKey: string;
  getElement: () => HTMLElement | null;
  getDialog: () => HTMLDialogElement | null;
  open: () => boolean;
  marker?: boolean;
}

export interface FindSession {
  open: boolean;
  query: string;
  caseSensitive: boolean;
  index: number;
  focusTick: number;
  focusedTick: number;
  opener: Element | null;
  /** Latest match anchor used to stay near the same spot across refreshes. */
  anchor: { text: string; from: number } | null;
}

export interface FindHooks {
  step: (delta: 1 | -1) => void;
  close: () => void;
}

const newSession = (): FindSession => ({
  open: false,
  query: '',
  caseSensitive: false,
  index: 0,
  focusTick: 0,
  focusedTick: 0,
  opener: null,
  anchor: null,
});

function isVisible(entry: FindEntry): boolean {
  const el = entry.getElement();
  if (!el || !el.isConnected) return false;
  const shown = entry.marker ? el.parentElement : el;
  if (!shown) return false;
  const checker = shown as { checkVisibility?: (options?: { visibilityProperty?: boolean }) => boolean };
  return typeof checker.checkVisibility === 'function' ? checker.checkVisibility({ visibilityProperty: true }) : true;
}

function hasCoveringSheet(): boolean {
  return !windowInPage() && document.querySelector('[aria-modal="true"]:not([hidden])') !== null;
}

function selectedQueryIn(root: HTMLElement | null): string | null {
  if (!root) return null;
  const selection = getSelection();
  if (!selection || selection.isCollapsed) return null;
  if (selection.anchorNode && !root.contains(selection.anchorNode)) return null;
  const text = selection.toString().trim();
  if (!text || text.includes('\n') || text.length > 200) return null;
  return text;
}

function restoreFocus(opener: Element | null) {
  if (
    opener instanceof HTMLElement &&
    opener.isConnected &&
    opener !== document.body &&
    opener !== document.documentElement
  ) {
    opener.focus();
  }
}

export class FindStore {
  private nextId = 1;
  private nextOwner = 1;
  private entries = new Map<number, FindEntry>();
  private pageSessions = new Map<string, FindSession>();
  private dialogSessions = new WeakMap<HTMLDialogElement, Map<string, FindSession>>();
  private hooks = new Map<string, FindHooks>();
  private dialogIds = new WeakMap<HTMLDialogElement, number>();
  private nextDialogId = 1;
  private version = 0;
  private listeners = new Set<() => void>();

  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };

  readonly getVersion = () => this.version;

  allocOwner() {
    return this.nextOwner++;
  }

  private emit() {
    this.version++;
    for (const listener of this.listeners) listener();
  }

  register(entry: Omit<FindEntry, 'id'>): number {
    const id = this.nextId++;
    this.entries.set(id, { ...entry, id });
    this.emit();
    return id;
  }

  unregister(id: number) {
    if (this.entries.delete(id)) this.emit();
  }

  private hookKey(dialog: HTMLDialogElement | null, slot: string): string {
    if (!dialog) return `p:${slot}`;
    let id = this.dialogIds.get(dialog);
    if (!id) {
      id = this.nextDialogId++;
      this.dialogIds.set(dialog, id);
    }
    return `d:${id}:${slot}`;
  }

  setHooks(dialog: HTMLDialogElement | null, slot: string, hooks: FindHooks | null) {
    const key = this.hookKey(dialog, slot);
    if (hooks) this.hooks.set(key, hooks);
    else this.hooks.delete(key);
  }

  getHooks(dialog: HTMLDialogElement | null, slot: string): FindHooks | undefined {
    return this.hooks.get(this.hookKey(dialog, slot));
  }

  private bucket(dialog: HTMLDialogElement | null): Map<string, FindSession> {
    if (!dialog) return this.pageSessions;
    let map = this.dialogSessions.get(dialog);
    if (!map) {
      map = new Map();
      this.dialogSessions.set(dialog, map);
    }
    return map;
  }

  session(dialog: HTMLDialogElement | null, slot: string): FindSession {
    const map = this.bucket(dialog);
    let current = map.get(slot);
    if (!current) {
      current = newSession();
      map.set(slot, current);
    }
    return current;
  }

  patchSession(dialog: HTMLDialogElement | null, slot: string, patch: Partial<FindSession>) {
    Object.assign(this.session(dialog, slot), patch);
    this.emit();
  }

  /** Picks the highest-priority visible entry in the given dialog (or main page when null). */
  winner(dialog: HTMLDialogElement | null, slot?: string): FindEntry | null {
    let best: FindEntry | null = null;
    for (const entry of this.entries.values()) {
      if (entry.getDialog() !== dialog) continue;
      if (slot !== undefined && entry.slot !== slot) continue;
      if (!isVisible(entry)) continue;
      if (!best || entry.priority > best.priority || (entry.priority === best.priority && entry.id > best.id)) {
        best = entry;
      }
    }
    return best;
  }

  /** Entry matching `slot` in `dialog`, including nested editors or non-text previews that override it. */
  winnerForSlot(slot: string, dialog: HTMLDialogElement | null): FindEntry | null {
    const inSlot = this.winner(dialog, slot);
    if (!inSlot) return null;
    const root = inSlot.getElement();
    let best: FindEntry = inSlot;
    for (const entry of this.entries.values()) {
      if (entry.id === inSlot.id || entry.getDialog() !== dialog) continue;
      if (entry.slot === slot || (root && entry.getElement() && root.contains(entry.getElement()))) {
        if (!isVisible(entry)) continue;
        if (entry.priority > best.priority || (entry.priority === best.priority && entry.id > best.id)) {
          best = entry;
        }
      }
    }
    return best;
  }

  /** Returns the currently open winning text slot for the topmost scope, if any. */
  activeOpen(dialog: HTMLDialogElement | null): { entry: FindEntry; session: FindSession } | null {
    const winner = this.winner(dialog);
    if (!winner || winner.kind !== 'text') return null;
    const session = this.session(dialog, winner.slot);
    return session.open ? { entry: winner, session } : null;
  }
}

export { restoreFocus };

const Context = createContext<{ store: FindStore; trigger: (entry: FindEntry) => void } | null>(null);

export function FindProvider({ children }: { children: ReactNode }) {
  const { t } = useI18n();
  const { notify } = useShell();
  const storeRef = useRef<FindStore>(null);
  if (!storeRef.current) storeRef.current = new FindStore();
  const store = storeRef.current;

  const trigger = useCallback(
    (entry: FindEntry) => {
      if (entry.kind === 'editor') {
        entry.open();
        return;
      }
      if (entry.kind === 'none') {
        notify({ tone: 'info', title: t('find.no_text') });
        return;
      }
      const dialog = entry.getDialog();
      const current = store.session(dialog, entry.slot);
      const picked = selectedQueryIn(entry.getElement());
      store.patchSession(dialog, entry.slot, {
        open: true,
        query: picked ?? current.query,
        index: picked !== null && picked !== current.query ? 0 : current.index,
        anchor: picked !== null && picked !== current.query ? null : current.anchor,
        opener: current.open ? current.opener : document.activeElement,
        focusTick: current.focusTick + 1,
      });
    },
    [notify, store, t],
  );

  // Capture Escape so an open find bar closes before dialogs, sheets, or narrow sidebars react.
  useEffect(() => {
    const onEscape = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.isComposing || listIsOpen()) return;
      const target = event.target instanceof Element ? event.target : null;
      if (target?.closest('.xterm, .code-editor, .cm-editor, .files-tree__find, .finder__field, .side input, .search input')) {
        return;
      }
      const top = windowInPage();
      if (hasCoveringSheet()) return;
      const active = store.activeOpen(top);
      if (!active) return;
      event.preventDefault();
      event.stopPropagation();
      const hooks = store.getHooks(top, active.entry.slot);
      if (hooks) hooks.close();
      else {
        const opener = active.session.opener;
        store.patchSession(top, active.entry.slot, { open: false, opener: null });
        restoreFocus(opener);
      }
    };
    addEventListener('keydown', onEscape, true);
    return () => {
      removeEventListener('keydown', onEscape, true);
    };
  }, [store]);

  // Bubble phase so CodeMirror handles Mod-f inside its shadow root first without firing twice.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.isComposing) return;
      const target = event.target instanceof Element ? event.target : null;
      if (target?.closest('.xterm')) return;

      if (event.key === 'F3' && !event.ctrlKey && !event.metaKey && !event.altKey) {
        if (target?.closest('.code-editor, .cm-editor')) return;
        const top = windowInPage();
        if (hasCoveringSheet()) return;
        const active = store.activeOpen(top);
        if (!active) return;
        event.preventDefault();
        store.getHooks(top, active.entry.slot)?.step(event.shiftKey ? -1 : 1);
        return;
      }

      if (event.key.toLowerCase() !== 'f' || !hasCommandKey(event) || event.shiftKey || event.altKey) return;
      if (listIsOpen()) return;
      const top = windowInPage();
      if (hasCoveringSheet()) {
        event.preventDefault();
        return;
      }
      const winner = store.winner(top);
      if (!winner) {
        // Inside an unregistered dialog, swallow Ctrl+F so the browser does not search behind it.
        if (top) event.preventDefault();
        return;
      }
      event.preventDefault();
      trigger(winner);
    };
    addEventListener('keydown', onKey);
    return () => {
      removeEventListener('keydown', onKey);
    };
  }, [store, trigger]);

  return <Context value={{ store, trigger }}>{children}</Context>;
}

export function useFindContext() {
  const value = useContext(Context);
  if (!value) throw new Error('FindProvider is missing');
  return value;
}

/** Registers a content element, editor, or non-text preview for Ctrl+F / ⌘F. */
export function useFindable(ref: RefObject<HTMLElement | null>, options: FindOptions) {
  const { store } = useFindContext();
  const { slot, fileKey = '', kind = 'text', priority = 0, open } = options;
  const openRef = useRef(open);
  openRef.current = open;

  useEffect(() => {
    const id = store.register({
      slot,
      kind,
      priority,
      fileKey,
      getElement: () => ref.current,
      getDialog: () => ref.current?.closest('dialog') ?? null,
      open: () => openRef.current?.() ?? false,
    });
    return () => {
      store.unregister(id);
    };
  }, [store, ref, slot, kind, priority, fileKey]);
}

/** Marks the active view as having no searchable text (image, PDF, audio, video). */
export function NoFind({ slot = 'media' }: { slot?: string }) {
  const { store } = useFindContext();
  const marker = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    const id = store.register({
      slot,
      kind: 'none',
      priority: 10,
      fileKey: '',
      marker: true,
      getElement: () => marker.current,
      getDialog: () => marker.current?.closest('dialog') ?? null,
      open: () => false,
    });
    return () => {
      store.unregister(id);
    };
  }, [store, slot]);
  return <span ref={marker} data-find-ignore hidden />;
}

/** Trigger action for the magnifying glass button in file and diff headers. */
export function useOpenFind(slot: string) {
  const { store, trigger } = useFindContext();
  return useCallback(() => {
    const top = windowInPage();
    const winner = store.winnerForSlot(slot, top);
    if (winner) trigger(winner);
  }, [store, trigger, slot]);
}
