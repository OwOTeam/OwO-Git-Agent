import { isAwaited, mayGlide, timing } from './byHand';

/**
 * What takes the place of something else after a click fades in: the page of
 * another tab, the next step of a form, or what was still loading. Only new
 * elements do that. What stays the same does not even blink.
 */

/** The children of an element and of everything around it, up to the area that belongs to it. */
export type Around = Map<Element, Set<Element>>;

/** Beyond one of these, nothing belongs to a switch any more. */
const AREA = '.app, .shell, .project__main, .work, dialog, .sheet, [role=dialog]';

export function around(element: Element): Around {
  const all: Around = new Map();
  for (let part = element.parentElement; part; part = part.parentElement) {
    all.set(part, new Set(part.children));
    if (part.matches(AREA)) break;
  }
  return all;
}

/** These come in their own way. */
const OWN = 'dialog, [popover], .unfold, .gone-row, [data-gliding], [inert]';
/** Below so many levels, a ground has enough of its own to show. */
const DEEP = 3;

const isClear = (element: Element) => {
  const { backgroundColor, backdropFilter } = getComputedStyle(element);
  return /^rgba\(.*, 0\)$|^transparent$/.test(backgroundColor) && (backdropFilter === 'none' || !backdropFilter);
};

/** A surface that fades would show what is behind it for a moment. So it stays, and what is on it fades. */
function partsOf(element: Element, deep = DEEP): HTMLElement[] {
  if (!(element instanceof HTMLElement) || element.matches(OWN) || element.getAnimations().length) return [];
  if (deep === 0 || isClear(element)) return [element];
  return [...element.children].flatMap((child) => partsOf(child, deep - 1));
}

function fade(elements: Element[], time: Parameters<typeof timing>[0]) {
  const how = timing(time);
  const seen = elements.flatMap((element) => partsOf(element)).filter((element) => element.getBoundingClientRect().top < innerHeight);
  for (const element of seen) element.animate([{ opacity: 0 }, { opacity: 1 }], how);
}

const newIn = (before: Around) =>
  [...before].flatMap(([part, children]) => (part.isConnected ? [...part.children].filter((child) => !children.has(child)) : []));

/** For a switch: `before` is what was around it when it was pressed. */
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
