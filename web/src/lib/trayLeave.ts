import { useEffect, useRef } from 'react';
import { flushSync } from 'react-dom';
import { desktop } from './desktop';
import { isCovered, listIsOpen, windowInPage } from './windows';

/** A tray click has to go through the same guards as a click beside the window. */
const panels = new Map<HTMLElement, () => void>();
const covers = new Set<() => void>();

export function onTrayLeave(area: HTMLElement, leave: () => void) {
  if (desktop) panels.set(area, leave);
  return () => void panels.delete(area);
}

/** A drawer that would hide the destination on narrow screens. */
export function useTrayCover(open: boolean, close: () => void) {
  const latest = useRef(close);
  latest.current = close;
  useEffect(() => {
    if (!desktop || !open) return;
    const dismiss = () => latest.current();
    covers.add(dismiss);
    return () => void covers.delete(dismiss);
  }, [open]);
}

export function leaveForTray(): boolean {
  if (listIsOpen()) return false;
  // Check after each close. A guard may refuse, or closing may itself ask a question.
  const before = new Map(panels);
  while (panels.size) {
    const area = windowInPage() ?? panels.keys().next().value;
    const leave = area && before.get(area);
    if (!area || !leave || leave !== panels.get(area)) return false;
    before.delete(area);
    flushSync(leave);
    if (panels.has(area)) return false;
  }
  if (isCovered()) return false;
  for (const close of [...covers]) flushSync(close);
  return !isCovered();
}
