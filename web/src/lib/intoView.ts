export interface Edges {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

/** What of an area is in the window. If hardly anything is, whoever scrolls down to it sees all of it. */
export function seenOf({ left, right, top, bottom }: Edges, height: number, least: number): Edges {
  const [from, to] = [Math.max(top, 0), Math.min(bottom, height)];
  return to - from < least ? { left, right, top, bottom } : { left, right, top: from, bottom: to };
}

const along = (from: number, to: number, start: number, end: number) =>
  // What can be seen already stays where it is, so that a small picture does not move at all.
  start >= from && end <= to ? 0 : (start + end - from - to) / 2;

/** Centre the lead if necessary. Leave the first visible neighbour's name intact
 * when there is room for both. The browser stops at the ends. */
export function wayTo(area: Edges, part: Edges, neighbours: Edges[] = []) {
  const left = along(area.left, area.right, part.left, part.right);
  let top = along(area.top, area.bottom, part.top, part.bottom);
  const edge = area.top + top;
  const gap = 8;
  for (const box of neighbours) {
    if (box.bottom <= edge || box.top >= edge + gap) continue;
    const reveal = box.top - area.top - gap;
    if (Math.max(part.bottom, box.bottom) - reveal <= area.bottom - gap) top = Math.min(top, reveal);
  }
  return { left, top };
}
