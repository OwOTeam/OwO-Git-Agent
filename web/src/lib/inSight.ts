/**
 * Whether the user has it in front of them: the window has the focus, and
 * nothing covers the middle of the element, such as a dialog or the edge of
 * the area it scrolls in.
 */
export function isInSight(element: Element): boolean {
  if (!document.hasFocus()) return false;
  const { left, top, width, height } = element.getBoundingClientRect();
  if (!width || !height || !element.checkVisibility({ visibilityProperty: true })) return false;
  const there = document.elementFromPoint(left + width / 2, top + height / 2);
  return there !== null && element.contains(there);
}
