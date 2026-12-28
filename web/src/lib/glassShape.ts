// The shapes of glass, worked out without a page.

/** Where something is on the screen, as `getBoundingClientRect` says it. */
export interface Place {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** What is cut away around the menu so that only the shape of the button is left. */
export function shapeOf(menu: Place, from: Place): string {
  const right = menu.left + menu.width - from.left - from.width;
  const bottom = menu.top + menu.height - from.top - from.height;
  const sides = [from.top - menu.top, right, bottom, from.left - menu.left].map((side) => `${Math.round(side)}px`);
  return `inset(${sides.join(' ')} round ${Math.round(Math.min(from.width, from.height) / 2)}px)`;
}

/** How wide the bent edge is. */
const EDGE = 22;

/** How far one point of the glass looks to the side, from -1 to 1 in both directions. */
export function bend(x: number, y: number, width: number, height: number, radius: number): [number, number] {
  const fromX = x - width / 2;
  const fromY = y - height / 2;
  const overX = Math.abs(fromX) - (width / 2 - radius);
  const overY = Math.abs(fromY) - (height / 2 - radius);
  const corner = Math.hypot(Math.max(overX, 0), Math.max(overY, 0));
  const depth = radius - corner - Math.min(Math.max(overX, overY), 0);
  const near = Math.min(1, Math.max(0, 1 - depth / Math.min(EDGE, height / 2.2)));
  const much = 1 - Math.sqrt(1 - near * near);
  if (corner > 0) return [(Math.sign(fromX) * Math.max(overX, 0) * much) / corner, (Math.sign(fromY) * Math.max(overY, 0) * much) / corner];
  return overX > overY ? [Math.sign(fromX) * much, 0] : [0, Math.sign(fromY) * much];
}
