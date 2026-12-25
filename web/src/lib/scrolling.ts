/** How long the bar stays after the last movement. */
const REST = 900;

/**
 * Marks what scrolls, for bars that hide themselves (`parts/scrollbars.css`).
 * A finger and a jump to the chosen file move a list without a pointer over it.
 */
export function showBarsWhileScrolling() {
  const ends = new WeakMap<Element, ReturnType<typeof setTimeout>>();
  const mark = ({ target }: Event) => {
    if (!(target instanceof HTMLElement) || !('quietBars' in target.dataset)) return;
    target.dataset.scrolling = '';
    clearTimeout(ends.get(target));
    ends.set(target, setTimeout(() => delete target.dataset.scrolling, REST));
  };
  // It does not bubble, so it is caught on the way down.
  document.addEventListener('scroll', mark, { capture: true, passive: true });
}
