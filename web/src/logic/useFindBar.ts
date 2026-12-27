import { useCallback, useEffect, useRef, useState, useSyncExternalStore, type RefObject } from 'react';
import { useI18n } from '../i18n';
import { collectBlocks, findInBlocks, lowerOf, MOST_HITS, rangeOfHit, type BlockHit, type CollectedBlock } from '../lib/textFind';
import { windowInPage } from '../lib/windows';
import { restoreFocus, useFindContext } from './find';
import { clearHighlights, paintHighlights, scrollMatchIntoView, selectFallback } from './findPaint';

const INSTANT_CHARS = 200_000;
const DEFER_MS = 60;
const MUTATION_MS = 80;
const SPEAK_MS = 350;

interface SearchSnapshot {
  blocks: CollectedBlock[];
  hits: BlockHit[];
  more: boolean;
  index: number;
  query: string;
  caseSensitive: boolean;
  fileKey: string;
}

type SearchReason = 'query' | 'case' | 'file' | 'mutation' | 'reopen';

/** Drives one FindBar bound to `slot` in its enclosing dialog or main page. */
export function useFindBar(slot: string, slotRef: RefObject<HTMLElement | null>) {
  const { store } = useFindContext();
  const { t, number } = useI18n();
  useSyncExternalStore(store.subscribe, store.getVersion);

  const dialog = slotRef.current?.closest('dialog') ?? null;
  const isTop = dialog === windowInPage();
  const winner = store.winnerForSlot(slot, dialog);
  const entry = winner?.kind === 'text' ? winner : null;
  const session = store.session(dialog, slot);
  const isShown = Boolean(entry && session.open);

  const ownerRef = useRef<number>(0);
  if (!ownerRef.current) ownerRef.current = store.allocOwner();
  const cacheRef = useRef<{ element: HTMLElement; blocks: CollectedBlock[]; chars: number } | null>(null);
  const lastMsRef = useRef(0);
  const snapshotRef = useRef<SearchSnapshot | null>(null);
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const mutationTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const speakTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const prevFileKeyRef = useRef('');
  const [counts, setCounts] = useState({ total: 0, more: false, index: 0, query: '' });
  const [spoken, setSpoken] = useState('');

  const describe = useCallback(
    (query: string, total: number, more: boolean, index: number) => {
      if (!query) return '';
      if (!total) return t('find.none');
      const current = number(index + 1);
      if (more) return t('find.more', { current, count: number(MOST_HITS) });
      return t('find.count', { current, count: number(total) });
    },
    [number, t],
  );

  const scheduleSpeak = useCallback((text: string, immediate = false) => {
    if (speakTimerRef.current) clearTimeout(speakTimerRef.current);
    if (immediate) {
      setSpoken(text);
      return;
    }
    speakTimerRef.current = setTimeout(() => {
      setSpoken(text);
    }, SPEAK_MS);
  }, []);

  const paintAndScroll = useCallback(
    (snapshot: SearchSnapshot, shouldScroll: boolean) => {
      if (!isTop) {
        clearHighlights(ownerRef.current);
        return;
      }
      const { blocks, hits, index } = snapshot;
      const ranges: Range[] = [];
      for (const hit of hits) {
        const range = rangeOfHit(blocks[hit.block]!, hit);
        if (range) ranges.push(range);
      }
      const currentRange = ranges[index] ?? null;
      const painted = paintHighlights(ownerRef.current, ranges, currentRange);
      if (!painted) selectFallback(currentRange);
      if (shouldScroll && currentRange) scrollMatchIntoView(currentRange, slotRef.current);
    },
    [isTop, slotRef],
  );

  const runSearch = useCallback(
    (reason: SearchReason): SearchSnapshot | null => {
      const root = entry?.getElement();
      if (!entry || !root || !session.open) {
        clearHighlights(ownerRef.current);
        return null;
      }
      if (!session.query) {
        snapshotRef.current = null;
        clearHighlights(ownerRef.current);
        setCounts({ total: 0, more: false, index: 0, query: '' });
        scheduleSpeak('', true);
        return null;
      }

      const began = performance.now();
      let cached = cacheRef.current;
      if (!cached || cached.element !== root || reason === 'file' || reason === 'mutation' || reason === 'reopen') {
        const blocks = collectBlocks(root);
        let chars = 0;
        for (const block of blocks) chars += block.text.length;
        cached = { element: root, blocks, chars };
        cacheRef.current = cached;
      }

      const queryInput = session.caseSensitive
        ? cached.blocks
        : cached.blocks.map((block) => ({ text: block.text, lower: lowerOf(block) }));
      const { hits, more } = findInBlocks(queryInput, session.query, session.caseSensitive, MOST_HITS);
      lastMsRef.current = performance.now() - began;

      let nextIndex = 0;
      if (hits.length > 0 && (reason === 'mutation' || reason === 'case' || reason === 'reopen')) {
        const anchor = session.anchor;
        const keep = anchor
          ? hits.findIndex((hit) => cached!.blocks[hit.block]!.text === anchor.text && hit.from === anchor.from)
          : -1;
        nextIndex = keep >= 0 ? keep : Math.min(session.index, hits.length - 1);
      }

      const chosen = hits[nextIndex];
      session.index = nextIndex;
      session.anchor = chosen ? { text: cached.blocks[chosen.block]!.text, from: chosen.from } : null;

      const snapshot: SearchSnapshot = {
        blocks: cached.blocks,
        hits,
        more,
        index: nextIndex,
        query: session.query,
        caseSensitive: session.caseSensitive,
        fileKey: entry.fileKey,
      };
      snapshotRef.current = snapshot;
      setCounts({ total: hits.length, more, index: nextIndex, query: session.query });
      paintAndScroll(snapshot, reason !== 'mutation');
      scheduleSpeak(describe(session.query, hits.length, more, nextIndex), reason !== 'query');
      return snapshot;
    },
    [describe, entry, paintAndScroll, scheduleSpeak, session],
  );

  const flushPending = useCallback(() => {
    if (timerRef.current) {
      clearTimeout(timerRef.current);
      timerRef.current = null;
      return runSearch('query');
    }
    return snapshotRef.current;
  }, [runSearch]);

  const step = useCallback(
    (delta: 1 | -1) => {
      const snap = flushPending() ?? runSearch('query');
      if (!snap || !snap.hits.length) return;
      const nextIndex = (snap.index + delta + snap.hits.length) % snap.hits.length;
      snap.index = nextIndex;
      const hit = snap.hits[nextIndex]!;
      session.index = nextIndex;
      session.anchor = { text: snap.blocks[hit.block]!.text, from: hit.from };
      setCounts({ total: snap.hits.length, more: snap.more, index: nextIndex, query: snap.query });
      paintAndScroll(snap, true);
      scheduleSpeak(describe(snap.query, snap.hits.length, snap.more, nextIndex), true);
    },
    [describe, flushPending, paintAndScroll, runSearch, scheduleSpeak, session],
  );

  const close = useCallback(() => {
    if (timerRef.current) clearTimeout(timerRef.current);
    if (mutationTimerRef.current) clearTimeout(mutationTimerRef.current);
    if (speakTimerRef.current) clearTimeout(speakTimerRef.current);
    const opener = session.opener;
    clearHighlights(ownerRef.current);
    snapshotRef.current = null;
    store.patchSession(dialog, slot, { open: false, opener: null });
    setSpoken('');
    restoreFocus(opener);
  }, [dialog, session, slot, store]);

  useEffect(() => {
    if (!isShown) return;
    store.setHooks(dialog, slot, { step, close });
    return () => {
      store.setHooks(dialog, slot, null);
    };
  }, [close, dialog, isShown, slot, step, store]);

  // Run searches on open, query, case toggle, file switch, or when returning to the top scope.
  useEffect(() => {
    if (!isShown || !entry || !isTop) {
      if (timerRef.current) clearTimeout(timerRef.current);
      clearHighlights(ownerRef.current);
      return;
    }
    const fileChanged = prevFileKeyRef.current !== entry.fileKey;
    prevFileKeyRef.current = entry.fileKey;
    const prev = snapshotRef.current;
    if (fileChanged || !prev || prev.caseSensitive !== session.caseSensitive || prev.fileKey !== entry.fileKey) {
      if (timerRef.current) clearTimeout(timerRef.current);
      const reason: SearchReason = fileChanged ? 'file' : !prev ? 'reopen' : 'case';
      runSearch(reason);
      return;
    }
    if (prev.query === session.query) {
      paintAndScroll(prev, false);
      return;
    }
    if (timerRef.current) clearTimeout(timerRef.current);
    const isHeavy = (cacheRef.current?.chars ?? 0) > INSTANT_CHARS || lastMsRef.current > 16;
    if (isHeavy) {
      timerRef.current = setTimeout(() => {
        timerRef.current = null;
        runSearch('query');
      }, DEFER_MS);
    } else {
      runSearch('query');
    }
  }, [entry, entry?.fileKey, isShown, isTop, paintAndScroll, runSearch, session.caseSensitive, session.query]);

  // Keep matches accurate across timed refreshes, lazy highlighting, and unfolded sections.
  useEffect(() => {
    const root = entry?.getElement();
    if (!isShown || !isTop || !root) return;
    const observer = new MutationObserver(() => {
      if (mutationTimerRef.current) clearTimeout(mutationTimerRef.current);
      mutationTimerRef.current = setTimeout(() => {
        mutationTimerRef.current = null;
        cacheRef.current = null;
        runSearch('mutation');
      }, MUTATION_MS);
    });
    observer.observe(root, {
      childList: true,
      subtree: true,
      characterData: true,
      attributes: true,
      attributeFilter: ['open', 'hidden', 'aria-hidden'],
    });
    return () => {
      observer.disconnect();
      if (mutationTimerRef.current) clearTimeout(mutationTimerRef.current);
    };
  }, [entry, isShown, isTop, runSearch]);

  useEffect(() => {
    return () => {
      if (timerRef.current) clearTimeout(timerRef.current);
      if (mutationTimerRef.current) clearTimeout(mutationTimerRef.current);
      if (speakTimerRef.current) clearTimeout(speakTimerRef.current);
      clearHighlights(ownerRef.current);
    };
  }, []);

  const ready = counts.query === session.query;
  return {
    shown: isShown,
    query: session.query,
    caseSensitive: session.caseSensitive,
    /** One more with every Ctrl+F, so that each of them brings the focus back to the field. */
    asked: session.focusTick,
    needsFocus: session.focusTick > session.focusedTick,
    markFocused: () => {
      session.focusedTick = session.focusTick;
    },
    total: ready ? counts.total : 0,
    statusText: ready ? describe(session.query, counts.total, counts.more, counts.index) : '',
    spoken,
    setQuery: (query: string) => store.patchSession(dialog, slot, { query, index: 0, anchor: null }),
    toggleCase: () => store.patchSession(dialog, slot, { caseSensitive: !session.caseSensitive }),
    next: () => step(1),
    previous: () => step(-1),
    close,
  };
}
