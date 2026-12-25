import { useEffect, useLayoutEffect, type RefObject } from 'react';
import { covered, freePlace, type Box, type InTheWay } from '../lib/freePlace';
import { pageTop } from '../lib/windows';

const CONTROLS = 'button, a[href], input, select, textarea, summary, [role=tab], [role=button], [contenteditable=true]';
/** One row of many can be scrolled to another place. */
const ROWS = 'li, tr, [role=listitem], [role=treeitem], [role=option], [role=row]';
const EDGE = 16;
/** More than any number of rows that a message can cover. */
const CONTROL = 100;
/** Afterwards, the buttons may be somewhere else. */
const MOVED = ['resize', 'scrollend', 'animationend', 'transitionend'];

/** What can be used right now, except in `box` itself. */
function controls(box: HTMLElement): InTheWay[] {
  const all = [...(box.closest('dialog') ?? document).querySelectorAll<HTMLElement>(CONTROLS)];
  return all.flatMap((control) => {
    if (box.contains(control)) return [];
    const { left, top, width, height } = control.getBoundingClientRect();
    // Not what is hidden, or scrolled out of its list.
    const seen = document.elementsFromPoint(left + width / 2, top + height / 2).includes(control);
    return seen ? [{ left, top, width, height, weight: control.closest(ROWS) ? 1 : CONTROL }] : [];
  });
}

/**
 * Keeps messages off the buttons. They stay where the style sheet puts them,
 * or go to the nearest place at which they cover none.
 */
export function useFreePlace(element: RefObject<HTMLElement | null>) {
  const place = () => {
    const box = element.current;
    if (!box) return;
    /** Without a place, the style sheet decides. */
    const put = (at?: Box) => {
      box.style.inset = at ? `${at.top}px auto auto ${at.left}px` : '';
      box.style.margin = at ? '0' : '';
    };
    if (!box.childElementCount) return put();
    const things = controls(box);
    const top = pageTop() + EDGE;
    const { clientWidth, clientHeight } = document.documentElement;
    const room: Box = { left: EDGE, top, width: clientWidth - 2 * EDGE, height: clientHeight - top - EDGE };
    const now = box.getBoundingClientRect();
    const fits = now.top >= pageTop() && now.left >= 0 && now.bottom <= clientHeight && now.right <= clientWidth;
    // Nothing moves away from under the pointer.
    if (fits && (covered(now, things) < CONTROL || box.matches(':hover, :focus-within'))) return;
    put();
    const { left, top: y, width, height } = box.getBoundingClientRect();
    const best = freePlace({ left, top: y, width, height }, room, things);
    if (best.left !== left || best.top !== y) put(best);
  };

  // With every new message, before it is painted.
  useLayoutEffect(place);

  // The page goes on below: after saving, other buttons take the place.
  useEffect(() => {
    let waiting = 0;
    const later = () => {
      if (!waiting && element.current?.childElementCount)
        waiting = window.setTimeout(() => {
          waiting = 0;
          place();
        }, 100);
    };
    const watcher = new MutationObserver(later);
    watcher.observe(document.body, { childList: true, subtree: true });
    // In the capture phase, since not all of them reach the window otherwise.
    for (const event of MOVED) addEventListener(event, later, true);
    return () => {
      clearTimeout(waiting);
      watcher.disconnect();
      for (const event of MOVED) removeEventListener(event, later, true);
    };
    // `place` only uses the element.
  }, [element]);
}
