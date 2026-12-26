import { flushSync } from 'react-dom';
import { giveUpGlass, isMoving } from '../lib/appearance';

/** For what only this interface moves. What both do after a click is in `lib/unfold.ts`, `flip.ts` and `arrive.ts`. */
export function run(element: Element, frames: Keyframe[], options: KeyframeAnimationOptions) {
  if (isMoving()) element.animate(frames, { fill: 'backwards', ...options });
}

const css = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

/** Slides the selected part of a segmented control to its new place. */
export function slide(from: { left: number; width: number }, to: HTMLElement) {
  const width = to.offsetWidth || 1;
  const start = `translateX(${from.left - to.offsetLeft}px) scaleX(${from.width / width})`;
  run(to, [{ transform: start }, { transform: 'none' }], {
    pseudoElement: '::before',
    duration: Number.parseFloat(css('--show')),
    easing: css('--spring'),
  });
}

let folding: ViewTransition | null = null;

/**
 * Lets the sidebar slide out or in, and everything beside it move along. The
 * browser moves pictures of the parts, so that even a long diff is laid out
 * only once. The page itself is in its new state from the start.
 */
export function fold(change: () => void) {
  if (!isMoving() || !document.startViewTransition) return change();
  const root = document.documentElement;
  // Gives the parts their names, see `shell.css`.
  root.dataset.folding = '';
  const mine = document.startViewTransition(() => flushSync(change));
  folding = mine;
  // A second click ends the first movement at once.
  mine.ready.catch(() => {});
  void mine.finished.finally(() => {
    if (folding === mine) delete root.dataset.folding;
  });
}

let checked = false;

/**
 * Measures once how smoothly a panel comes down. Below 25 frames per second
 * the surfaces become solid; everything else keeps moving.
 */
export function measureOnce() {
  if (checked || !isMoving() || document.hidden) return;
  checked = true;
  let frames = -1;
  let start = 0;
  const count = (now: number) => {
    if (++frames === 0) start = now;
    if (now - start < 360) requestAnimationFrame(count);
    else if (frames / (now - start) < 0.025) giveUpGlass();
  };
  requestAnimationFrame(count);
}
