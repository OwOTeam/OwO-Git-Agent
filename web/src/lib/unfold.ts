import { mayGlide, timing } from './byHand';

/**
 * Pushes a part open and shut, so that what is below moves along. The part is
 * a box with one element in it: the box changes its height, and the element
 * always has the height it needs. While it moves, the box has `data-gliding`.
 * For Go readers: nothing here knows React; `parts/Unfold.tsx` uses it.
 */

/** So many elements, which are a few hundred rows, are not laid out again for every picture. */
const MANY = 1_200;

export interface Look {
  height: number;
  opacity: number;
}

const SHUT: Look = { height: 0, opacity: 0 };

/** Longer than the window, or very many rows: it only fades and has its whole height at once. */
export const isTooLong = (height: number, elements: number, screen: number) => height > screen || elements > MANY;

/** The way from one look to the other, and the share of the time it takes. Half the way back needs less than all of it. */
export function wayOf(from: Look, opens: boolean, full: number, tooLong: boolean): { frames: Keyframe[]; share: number } {
  const to = opens ? { height: full, opacity: 1 } : SHUT;
  if (tooLong) return { frames: [{ opacity: from.opacity }, { opacity: to.opacity }], share: 0.5 };
  const px = ({ height, opacity }: Look): Keyframe => ({ height: `${height}px`, opacity });
  const share = full > 0 ? Math.abs(to.height - from.height) / full : 1;
  return { frames: [px(from), px(to)], share: Math.min(1, Math.max(0.35, share)) };
}

interface Going {
  opens: boolean;
  animations: Animation[];
}

const going = new WeakMap<HTMLElement, Going>();

const contentOf = (box: HTMLElement) => box.firstElementChild as HTMLElement;
const lookOf = (box: HTMLElement): Look => ({ height: box.offsetHeight, opacity: Number(getComputedStyle(box).opacity) });

/** Ends it at once. The box looks as if nothing had ever moved it. */
export function stop(box: HTMLElement) {
  for (const animation of going.get(box)?.animations ?? []) animation.cancel();
  going.delete(box);
  delete box.dataset.gliding;
}

/**
 * A list with spaces between its rows has one more as soon as there is one more
 * row, even an empty one. The row above takes it back until the box is open.
 */
function spaceAbove(box: HTMLElement) {
  const row = box.previousElementSibling;
  if (!box.parentElement || !(row instanceof HTMLElement)) return null;
  const { display, flexDirection, gridTemplateColumns, rowGap } = getComputedStyle(box.parentElement);
  const isColumn = display.endsWith('grid') ? !gridTemplateColumns.trim().includes(' ') : display.endsWith('flex') && flexDirection.startsWith('column');
  const space = isColumn ? Number.parseFloat(rowGap) || 0 : 0;
  return space ? { row, space, margin: Number.parseFloat(getComputedStyle(row).marginBottom) || 0 } : null;
}

function move(box: HTMLElement, opens: boolean, from: Look, onEnd?: () => void): boolean {
  stop(box);
  const content = contentOf(box);
  // What fills the rest of a column has no height of its own any more as soon as it folds.
  const fills = box.dataset.fills !== undefined;
  const full = fills && !opens ? from.height : content.offsetHeight;
  const tooLong = isTooLong(Math.max(full, from.height), content.getElementsByTagName('*').length, innerHeight);
  if (fills && tooLong) return false;
  const { frames, share } = wayOf(from, opens, full, tooLong);
  const { duration, easing } = timing('--p-unfold');
  // What is shut stays shut until it is out of the page.
  const how: KeyframeAnimationOptions = { duration: duration * share, easing, fill: opens ? 'none' : 'forwards' };
  const animations = [box.animate(frames, how)];
  const above = tooLong ? null : spaceAbove(box);
  if (above && full) {
    const margin = (height: number): Keyframe => ({ marginBottom: `${above.margin - above.space * (1 - Math.min(1, height / full))}px` });
    animations.push(above.row.animate([margin(from.height), margin(opens ? full : 0)], how));
  }
  box.dataset.gliding = '';
  going.set(box, { opens, animations });
  animations[0]!.onfinish = () => {
    onEnd?.();
    stop(box);
  };
  return true;
}

/** From where it is now to all of it. False: nothing moves, it is simply there. */
export function unfold(box: HTMLElement): boolean {
  const from = going.has(box) ? lookOf(box) : SHUT;
  stop(box);
  return mayGlide() && move(box, true, from);
}

/**
 * `onEnd` takes it out of the page. False: nothing moves, and the caller does
 * that right away. `height` is what it had before the page around it changed.
 */
export function fold(box: HTMLElement, onEnd: () => void, height = box.offsetHeight): boolean {
  const from = { ...lookOf(box), height };
  stop(box);
  return mayGlide() && move(box, false, from, onEnd);
}

/**
 * What is in an open box can grow, for example when something has arrived. The
 * box follows it, but only if that is the answer to a click.
 */
export function follow(box: HTMLElement): () => void {
  const content = contentOf(box);
  let [width, height] = [content.offsetWidth, content.offsetHeight];
  const watch = new ResizeObserver(() => {
    const [oldWidth, oldHeight] = [width, height];
    [width, height] = [content.offsetWidth, content.offsetHeight];
    // The window has another size, or a part inside moves by itself.
    if (width !== oldWidth || height === oldHeight || box.querySelector('[data-gliding]')) return;
    const now = going.get(box);
    if (now ? now.opens : mayGlide()) move(box, true, now ? lookOf(box) : { height: oldHeight, opacity: 1 });
  });
  watch.observe(content);
  return () => watch.disconnect();
}

const CONTROLS = 'button:not(:disabled), a[href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), summary';

/** The button a part belongs to: the nearest one above it that says whether something is open, or else the last control there. */
export function buttonOf(box: HTMLElement): HTMLElement | null {
  for (let part: Element | null = box; part && !part.matches('dialog, main, body'); part = part.parentElement) {
    for (let row = part.previousElementSibling; row; row = row.previousElementSibling) {
      const all = [...(row.matches(CONTROLS) ? [row] : []), ...row.querySelectorAll(CONTROLS)] as HTMLElement[];
      const found = all.findLast((one) => one.hasAttribute('aria-expanded')) ?? all.at(-1);
      if (found) return found;
    }
  }
  return null;
}
