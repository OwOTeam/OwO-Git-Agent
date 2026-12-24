import { isMoving } from './appearance';

/** Pixels per second: slow enough to read. */
const SPEED = 45;
/** Seconds at both ends. */
const REST = 0.9;

let stop: (() => void) | null = null;

const isCut = (element: Element) =>
  getComputedStyle(element).textOverflow === 'ellipsis' && element.scrollWidth > element.clientWidth + 1;

/**
 * Text that ends in "…" runs through while the pointer is on it, again and
 * again. One listener serves both interfaces, so no text can be forgotten.
 * Without motion, the text is shown as a hint instead.
 */
export function startMarquees() {
  const enter = (event: PointerEvent) => {
    if (event.pointerType !== 'mouse') return;
    let element = event.target instanceof Element ? event.target : null;
    // The text itself may be in a part of the element that is cut.
    for (let steps = 0; element && steps < 3 && !isCut(element); steps++) element = element.parentElement;
    if (!element || !isCut(element) || !(element instanceof HTMLElement)) return;
    if (element.dataset.marquee !== undefined) return;
    stop?.();
    if (isMoving()) run(element);
    else if (!element.closest('[title]')) element.title = element.textContent ?? '';
  };
  document.addEventListener('pointerover', enter);
  return () => document.removeEventListener('pointerover', enter);
}

function run(element: HTMLElement) {
  element.dataset.marquee = '';
  const way = element.scrollWidth - element.clientWidth;
  const there = way / SPEED;
  const start = performance.now();
  let frame = 0;
  const step = (now: number) => {
    // Rest, run to the end, rest, and start again.
    const at = ((now - start) / 1000) % (REST + there + REST);
    element.scrollLeft = Math.min(way, Math.max(0, at - REST) * SPEED);
    frame = requestAnimationFrame(step);
  };
  frame = requestAnimationFrame(step);
  const end = () => {
    cancelAnimationFrame(frame);
    element.removeEventListener('pointerleave', end);
    element.scrollLeft = 0;
    delete element.dataset.marquee;
    stop = null;
  };
  element.addEventListener('pointerleave', end);
  stop = end;
}
