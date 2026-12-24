import { PerimeterRegistry, type CellStateStyle } from '@maxgraph/core';
import type { Cell } from './read';
import { SAME_AS } from './shapes';

/* Fixed on purpose: a diagram is drawn on white paper in both themes. */
export const PAPER = '#ffffff';
export const INK = '#000000';

/** The presets of draw.io, which differ from those of the library. */
const VERTEX: CellStateStyle = {
  shape: 'rectangle',
  perimeter: 'rectanglePerimeter',
  fillColor: PAPER,
  strokeColor: INK,
  fontColor: INK,
  align: 'center',
  verticalAlign: 'middle',
};
const EDGE: CellStateStyle = {
  shape: 'connector',
  endArrow: 'classic',
  strokeColor: INK,
  fontColor: INK,
  fontSize: 11,
  align: 'center',
  verticalAlign: 'middle',
};
const NAMED: Record<string, CellStateStyle> = {
  text: { fillColor: 'none', strokeColor: 'none', align: 'left', verticalAlign: 'top' },
  edgeLabel: { fillColor: 'none', strokeColor: 'none', fontSize: 11, labelBackgroundColor: PAPER },
  label: { fontStyle: 1, align: 'left', spacing: 2, spacingLeft: 52, rounded: true },
  icon: { fillColor: 'none', strokeColor: 'none' },
  group: { fillColor: 'none', strokeColor: 'none', verticalAlign: 'top' },
  swimlane: { shape: 'swimlane', startSize: 23, fontStyle: 1, verticalAlign: 'middle' },
  ellipse: { shape: 'ellipse', perimeter: 'ellipsePerimeter' },
  rhombus: { shape: 'rhombus', perimeter: 'rhombusPerimeter' },
  triangle: { shape: 'triangle', perimeter: 'trianglePerimeter' },
  line: { shape: 'line', strokeWidth: 4 },
  image: { shape: 'image', verticalAlign: 'top', verticalLabelPosition: 'bottom' },
};

export type Style = CellStateStyle & Record<string, string | number | boolean | undefined>;

export function styleOf(cell: Cell): Style {
  const style = { ...(cell.kind === 'edge' ? EDGE : VERTEX) } as Style;
  for (const [name, value] of Object.entries(cell.style)) {
    if (value === '') Object.assign(style, NAMED[name]);
  }
  for (const [name, value] of Object.entries(cell.style)) {
    if (value === '') continue;
    if (/color$/i.test(name)) style[name] = colour(name, value);
    else style[name] = value.trim() !== '' && Number.isFinite(Number(value)) ? Number(value) : value;
  }
  if (style.gradientColor) style.gradientDirection ??= 'south';
  const shape = String(style.shape);
  style.shape = (SAME_AS[shape] ?? shape) as Style['shape'];
  if (typeof style.perimeter === 'string' && !PerimeterRegistry.get(style.perimeter)) {
    style.perimeter = 'rectanglePerimeter';
  }
  if (typeof style.image === 'string') style.image = picture(style.image) ?? undefined;
  return style;
}

/** `default` and `light-dark(#fff, #000)` stand for the colour on paper. */
export function colour(name: string, value: string): string {
  if (value === 'default') return name === 'fillColor' || name === 'swimlaneFillColor' ? PAPER : INK;
  return value.match(/^light-dark\(\s*([^,()]+|\w+\([^)]*\))\s*,/)?.[1]?.trim() ?? value;
}

/** Only pictures inside the file: others would have to be fetched. */
function picture(address: string): string | null {
  if (!address.startsWith('data:image/')) return null;
  // The style uses ";" itself, so draw.io leaves out ";base64".
  return /^data:image\/[\w.+-]+,(?!%3C|<)/i.test(address) ? address.replace(',', ';base64,') : address;
}
