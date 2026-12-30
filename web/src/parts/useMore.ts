import { useEffect, useRef, type RefObject } from 'react';

/** Marks on which side of a row there is more than one sees, for the styles. */
export function markMore(row: HTMLElement) {
  row.toggleAttribute('data-before', row.scrollLeft > 1);
  row.toggleAttribute('data-after', row.scrollLeft < row.scrollWidth - row.clientWidth - 1);
}

/** Whether a scrolling column has more content below the visible edge. */
export const hasMoreBelow = (area: Pick<HTMLElement, 'scrollTop' | 'scrollHeight' | 'clientHeight'>) =>
  area.scrollTop < area.scrollHeight - area.clientHeight - 1;

/** Marks whether more content lies below a scrolling column, for the styles. */
export function markMoreBelow(area: HTMLElement) {
  area.toggleAttribute('data-more-below', hasMoreBelow(area));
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

/** Keeps `data-more-below` up to date on a scrolling column, including when its content grows. */
export function useMoreBelow<Area extends HTMLElement>(ref: RefObject<Area | null>, shown: unknown, inner?: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const area = ref.current;
    if (!area) return;
    const mark = () => markMoreBelow(area);
    const observe = (watch: ResizeObserver) => {
      watch.disconnect();
      watch.observe(area);
      const target = inner?.current;
      if (target) watch.observe(target);
      else for (const child of area.children) watch.observe(child);
    };
    const sizes = new ResizeObserver(mark);
    observe(sizes);
    const list = !inner && new MutationObserver(() => {
      observe(sizes);
      mark();
    });
    if (list) list.observe(area, { childList: true });
    area.addEventListener('scroll', mark, { passive: true });
    mark();
    return () => {
      sizes.disconnect();
      if (list) list.disconnect();
      area.removeEventListener('scroll', mark);
    };
  }, [ref, shown, inner]);
}
