import { useEffect, useRef } from 'react';

/** Keeps the chosen tab in sight, in a row that scrolls sideways where it does not fit. */
export function useChosenInView(chosen: string) {
  const row = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const show = () => {
      const tab = row.current?.querySelector('[aria-selected=true]');
      if (!tab) return;
      // Only the row moves, not what the row is in.
      row.current!.scrollLeft += tab.getBoundingClientRect().left - row.current!.getBoundingClientRect().left - 16;
    };
    // Calls it at once, and again when the row gets narrower.
    const watch = new ResizeObserver(show);
    watch.observe(row.current!);
    return () => watch.disconnect();
  }, [chosen]);
  return row;
}
