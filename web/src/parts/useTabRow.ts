import { useEffect, useRef } from 'react';

/** How much of the neighbour stays in sight, so that one sees there is more. */
const PEEK = 48;
/** A click with a shaky hand is no drag. */
const SLACK = 5;

/**
 * A row of tabs that may be wider than its place. The chosen tab is always
 * brought into sight and never put back to the start. The mouse can drag the
 * row to reach the others; a finger scrolls it anyway.
 */
export function useTabRow(chosen: string) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const row = ref.current!;
    // Who looks at the other tabs is not taken back when a number changes.
    let follows = true;
    const place = () => row.querySelector('[aria-selected=true]')?.getBoundingClientRect();
    const mark = () => {
      row.toggleAttribute('data-before', row.scrollLeft > 1);
      row.toggleAttribute('data-after', row.scrollLeft < row.scrollWidth - row.clientWidth - 1);
    };
    const show = () => {
      const tab = place();
      if (tab && follows) {
        // Only the row moves, not what the row is in.
        const area = row.getBoundingClientRect();
        const peek = Math.max(0, Math.min(PEEK, (area.width - tab.width) / 2));
        if (tab.left < area.left + peek) row.scrollLeft += tab.left - area.left - peek;
        else if (tab.right > area.right - peek) row.scrollLeft += tab.right - area.right + peek;
      }
      mark();
    };
    const onScroll = () => {
      const tab = place();
      const area = row.getBoundingClientRect();
      follows = !tab || (tab.left >= area.left - 1 && tab.right <= area.right + 1);
      mark();
    };
    // Before anything else: a scroll that is still on its way for the tab before
    // would count as looking at the others.
    show();
    // Again when the row or the words in it change their width.
    const watch = new ResizeObserver(show);
    for (const element of [row, ...row.children]) watch.observe(element);
    row.addEventListener('scroll', onScroll);
    return () => {
      watch.disconnect();
      row.removeEventListener('scroll', onScroll);
    };
  }, [chosen]);

  useEffect(() => {
    const row = ref.current!;
    let from: { x: number; left: number } | null = null;
    let dragged = false;
    const onDown = (event: PointerEvent) => {
      const fits = row.scrollWidth <= row.clientWidth;
      from = event.pointerType === 'mouse' && event.button === 0 && !fits ? { x: event.clientX, left: row.scrollLeft } : null;
    };
    const onMove = (event: PointerEvent) => {
      if (!from) return;
      // The button was let go outside of the row.
      if (!(event.buttons & 1)) return onUp();
      const way = event.clientX - from.x;
      if (!dragged && Math.abs(way) < SLACK) return;
      if (!dragged) {
        dragged = true;
        row.dataset.dragged = '';
        row.setPointerCapture(event.pointerId);
      }
      row.scrollLeft = from.left - way;
    };
    const onUp = () => {
      from = null;
      delete row.dataset.dragged;
      // The click that ends the drag comes right after this.
      setTimeout(() => (dragged = false));
    };
    const onClick = (event: MouseEvent) => {
      if (!dragged) return;
      event.preventDefault();
      event.stopPropagation();
    };
    const leave = new AbortController();
    const { signal } = leave;
    row.addEventListener('pointerdown', onDown, { signal });
    row.addEventListener('pointermove', onMove, { signal });
    row.addEventListener('pointerup', onUp, { signal });
    row.addEventListener('pointercancel', onUp, { signal });
    row.addEventListener('click', onClick, { signal, capture: true });
    return () => leave.abort();
  }, []);

  return ref;
}
