import { useLayoutEffect, type RefObject } from 'react';

/** Narrower than this, the tabs get a line of their own. In rem, so it grows with the letters. */
const LEAST = 20;
/** The title always gets this much. */
const TITLE = 10;

/**
 * Keeps the tabs in the middle of the toolbar, whatever the language: both
 * sides get the same width, which the wider one of them needs. CSS cannot know
 * that width, so it is measured here and used in `shell.css`.
 */
export function useRoom(middle: RefObject<HTMLElement | null>) {
  useLayoutEffect(() => {
    const tabs = middle.current;
    const bar = tabs?.closest<HTMLElement>('.top');
    const actions = tabs?.nextElementSibling;
    if (!tabs || !bar || !actions) return;
    const measure = () => {
      const shown = [...actions.children].map((item) => item.getBoundingClientRect()).filter((box) => box.width);
      const ends = shown.length ? Math.ceil(shown.at(-1)!.right - shown[0]!.left) : 0;
      const { paddingLeft, paddingRight, columnGap } = getComputedStyle(bar);
      const rem = parseFloat(getComputedStyle(document.documentElement).fontSize);
      const whole = bar.clientWidth - parseFloat(paddingLeft) - parseFloat(paddingRight);
      const room = Math.floor(whole - 2 * (Math.max(ends, TITLE * rem) + parseFloat(columnGap)));
      bar.style.setProperty('--ends', `${ends}px`);
      bar.style.setProperty('--room', `${Math.max(0, room)}px`);
      bar.dataset.lines = room < Math.min(tabs.firstElementChild!.scrollWidth, LEAST * rem) ? 'two' : 'one';
    };
    const watch = new ResizeObserver(measure);
    for (const element of [bar, ...actions.children, ...tabs.children]) watch.observe(element);
    measure();
    return () => watch.disconnect();
  }, [middle]);
}
