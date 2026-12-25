import { useEffect, useRef, type RefObject } from 'react';

/** Marks on which side of a row there is more than one sees, for the styles. */
export function markMore(row: HTMLElement) {
  row.toggleAttribute('data-before', row.scrollLeft > 1);
  row.toggleAttribute('data-after', row.scrollLeft < row.scrollWidth - row.clientWidth - 1);
}

/** Keeps the marks up to date for an area around one picture. `shown` is what decides whether there is one. */
export function useMore<Area extends HTMLElement>(shown: unknown): RefObject<Area | null> {
  const ref = useRef<Area>(null);
  useEffect(() => {
    const area = ref.current;
    if (!area) return;
    const mark = () => markMore(area);
    const watch = new ResizeObserver(mark);
    for (const element of [area, ...area.querySelectorAll('img')]) watch.observe(element);
    area.addEventListener('scroll', mark);
    return () => {
      watch.disconnect();
      area.removeEventListener('scroll', mark);
    };
  }, [shown]);
  return ref;
}
