import { useLayoutEffect, useState, type RefObject } from 'react';

/** Start indices of new lines. Keep the order and use the fewest lines, then
 * minimise the variance of the tab counts (their sum is fixed). */
export function tabBreaks(widths: number[], room: number, gap: number) {
  const best = [{ lines: 0, squares: 0, breaks: [] as number[] }];
  for (let end = 1; end <= widths.length; end++) {
    let width = 0;
    for (let start = end - 1; start >= 0; start--) {
      width += widths[start]! + (start === end - 1 ? 0 : gap);
      // A single oversized tab still needs its own line.
      if (width > room && start < end - 1) break;
      const before = best[start]!;
      const lines = before.lines + 1;
      const squares = before.squares + (end - start) ** 2;
      const old = best[end];
      if (!old || lines < old.lines || (lines === old.lines && squares < old.squares)) {
        best[end] = { lines, squares, breaks: start ? [...before.breaks, start] : [] };
      }
    }
  }
  return best.at(-1)!.breaks;
}

/** Measure the space available to the whole list, not the width left after wrapping. */
export function useTabBreaks(ref: RefObject<HTMLElement | null>, container: string | null, keys: string) {
  const [breaks, setBreaks] = useState<number[]>([]);
  useLayoutEffect(() => {
    const row = ref.current;
    const bar = container && row?.closest(container);
    if (!row || !bar) return;
    const tabs = [...row.querySelectorAll('[role=tab]')];
    const measure = () => {
      const { paddingLeft, paddingRight } = getComputedStyle(bar);
      const room = bar.clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight);
      const gap = parseFloat(getComputedStyle(row).columnGap) || 0;
      const next = tabBreaks(tabs.map((tab) => tab.getBoundingClientRect().width), room, gap);
      setBreaks((old) => old.join() === next.join() ? old : next);
    };
    const observer = new ResizeObserver(measure);
    for (const element of [bar, ...tabs]) observer.observe(element);
    measure();
    return () => observer.disconnect();
  }, [ref, container, keys]);
  return container ? breaks : [];
}
