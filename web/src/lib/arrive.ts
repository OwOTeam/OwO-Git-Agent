import { isAwaited, mayGlide, timing } from './byHand';

/**
 * What takes the place of something else after a click fades in: the page of
 * another tab, or what was still loading. Only new elements do that. What stays
 * the same does not even blink. What went is gone at once: two texts on top of
 * each other cannot be read.
 */

/** The elements of an area, each with its children. */
export type Around = Map<Element, Set<Element>>;

/** Beyond the nearest of these, nothing belongs to a switch any more. */
const AREA = '.talk-map__sheet, dialog, [role=dialog], .sheet, .project, .work, .shell, .app';
/** So many levels and elements are looked at. Further down are only rows and words. */
const [LEVELS, MOST, MOST_CHILDREN] = [9, 1_500, 60];

export function around(element: Element): Around {
  const all: Around = new Map();
  let level = [element.closest(AREA) ?? element.parentElement ?? element];
  for (let depth = 0; depth < LEVELS && level.length && all.size < MOST; depth++) {
    for (const part of level) all.set(part, new Set(part.children));
    level = level.filter((part) => part.childElementCount <= MOST_CHILDREN).flatMap((part) => [...part.children]);
  }
  return all;
}

const newIn = (before: Around) =>
  [...before].flatMap(([part, children]) => (part.isConnected ? [...part.children].filter((child) => !children.has(child)) : []));

/** These come in their own way. */
const OWN = 'dialog, [popover], .unfold, .gone-row, [data-gliding] *, [inert]';
/** Below so many surfaces, one is allowed to fade itself. */
const DEEP = 3;

const isClear = (element: Element) => {
  const { backgroundColor, backdropFilter } = getComputedStyle(element);
  return /^rgba\(.*, 0\)$|^transparent$/.test(backgroundColor) && (!backdropFilter || backdropFilter === 'none');
};

/** A surface that fades would show what is behind it for a moment. So it stays, and what is on it fades. */
function partsOf(element: Element, deep = DEEP): HTMLElement[] {
  if (!(element instanceof HTMLElement) || element.matches(OWN) || element.getAnimations().length) return [];
  if (deep === 0 || isClear(element)) return [element];
  return [...element.children].flatMap((child) => partsOf(child, deep - 1));
}

/** Pictures in buttons and labels in a row change as well. That is no arrival. */
const isPart = (element: HTMLElement) => {
  const { top, width, height } = element.getBoundingClientRect();
  return top < innerHeight && width >= 40 && height >= 20;
};

function fade(elements: Element[], time: Parameters<typeof timing>[0]) {
  const how = timing(time);
  const parts = elements.flatMap((element) => partsOf(element)).filter(isPart);
  for (const part of parts) part.animate([{ opacity: 0 }, { opacity: 1 }], how);
}

/** For a switch: `before` is what was there when it was pressed. */
export function fadeNew(before: Around) {
  if (mayGlide()) fade(newIn(before), '--p-glide');
}

/**
 * For the sign that something is loading: `sign` is about to go, and what comes
 * in its place fades in. Nothing does that when a page has only just opened.
 */
export function fadeNext(sign: Element) {
  if (!isAwaited()) return;
  const before = around(sign);
  // React changes the whole page in one go, and is done with it by then.
  queueMicrotask(() => fade(newIn(before), '--p-time'));
}
