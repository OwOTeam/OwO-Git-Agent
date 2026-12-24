/** Can this element take the focus? A folded sidebar cannot. */
const seen = (element: Element | null): element is HTMLElement =>
  element instanceof HTMLElement &&
  element.isConnected &&
  element.checkVisibility({ visibilityProperty: true }) &&
  !element.closest('[inert]');

/** A button that was disabled stays `activeElement`, although it is lost. */
const lost = () => {
  const active = document.activeElement;
  return !active || active === document.body || (active as HTMLButtonElement).disabled || !seen(active);
};

/**
 * Moves the focus to the first of these that is visible. Without `force`, only
 * if it was lost, so that nobody is interrupted while typing.
 */
export function land(targets: (Element | null | undefined)[], force = false) {
  if (!force && !lost()) return;
  const target = targets.find((element) => element && seen(element)) as HTMLElement | undefined;
  if (!target) return;
  if (!target.matches('a[href],button,input,select,textarea,summary')) target.tabIndex = -1;
  target.focus({ preventScroll: true });
  target.scrollIntoView({ block: 'nearest' });
}
