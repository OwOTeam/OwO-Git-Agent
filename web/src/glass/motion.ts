import { giveUpGlass, isMoving } from '../lib/appearance';

/** The only place that starts animations by script, so one switch stops all. */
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
