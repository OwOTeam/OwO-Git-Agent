/** Somebody points at this name, or has its desk open, so all of it is shown. */
export const isUnfolded = (plate: Element) => plate.matches(':hover, :focus-within, [data-open]');

/** Whether a name keeps something back: it is only a mark, or what its desk does is left out. */
function isFolded(plate: Element): boolean {
  if (plate.hasAttribute('data-small') && !isUnfolded(plate)) return true;
  const rest = plate.querySelector('.plate__doing');
  return rest !== null && rest.getClientRects().length === 0;
}

/**
 * A finger cannot point at something before it taps it. So the first tap on a
 * name that keeps something back shows it, and the second one does what a click
 * does. Asked when the finger comes down: until the click, the browser itself
 * has moved the focus. Says whether this tap only shows.
 */
export const onlyShows = (plate: Element | null, pointer: string): boolean => pointer === 'touch' && plate !== null && isFolded(plate);

export const unfold = (plate: Element) => plate.querySelector('button')!.focus({ preventScroll: true });
