import {
  EdgeMarkerRegistry,
  PerimeterRegistry,
  Point,
  Shape,
  ShapeRegistry,
  registerDefaultStyleElements,
  type AbstractCanvas2D,
  type CellStateStyle,
  type MarkerFactoryFunction,
  type PerimeterFunction,
} from '@maxgraph/core';

/**
 * The shapes draw.io adds to the library it is built on: those of its
 * "General" and "Flowchart" palettes. Anything else becomes a rectangle.
 */
type Style = CellStateStyle & Record<string, unknown>;
type Corner = [x: number, y: number];
/** Fills and outlines the shape; `lines` come on top without a filling. */
interface Drawing {
  outline: (c: AbstractCanvas2D, w: number, h: number, size: number) => void;
  lines?: (c: AbstractCanvas2D, w: number, h: number, size: number) => void;
  /** Default of the style `size`: a length, or below 1 a share. */
  size?: number;
}

const polygon = (corners: (w: number, h: number, size: number) => Corner[]): Drawing['outline'] => (c, w, h, size) => {
  corners(w, h, size).forEach(([x, y], at) => (at ? c.lineTo(x, y) : c.moveTo(x, y)));
  c.close();
};
const line = (c: AbstractCanvas2D, ...points: Corner[]) =>
  points.forEach(([x, y], at) => (at ? c.lineTo(x, y) : c.moveTo(x, y)));

const box = polygon((w, h) => [[0, 0], [w, 0], [w, h], [0, h]]);

const POLYGONS: Record<string, { size: number; corners: (w: number, h: number, size: number) => Corner[] }> = {
  parallelogram: { size: 20, corners: (w, h, s) => [[s, 0], [w, 0], [w - s, h], [0, h]] },
  trapezoid: { size: 20, corners: (w, h, s) => [[s, 0], [w - s, 0], [w, h], [0, h]] },
  step: { size: 20, corners: (w, h, s) => [[0, 0], [w - s, 0], [w, h / 2], [w - s, h], [0, h], [s, h / 2]] },
  hexagon: { size: 20, corners: (w, h, s) => [[s, 0], [w - s, 0], [w, h / 2], [w - s, h], [s, h], [0, h / 2]] },
  card: { size: 30, corners: (w, h, s) => [[s, 0], [w, 0], [w, h], [0, h], [0, s]] },
  manualInput: { size: 30, corners: (w, h, s) => [[0, s], [w, 0], [w, h], [0, h]] },
  loopLimit: { size: 20, corners: (w, h, s) => [[s, 0], [w - s, 0], [w, s * 0.8], [w, h], [0, h], [0, s * 0.8]] },
  offPageConnector: { size: 0.375, corners: (w, h, s) => [[0, 0], [w, 0], [w, h - s], [w / 2, h], [0, h - s]] },
  singleArrow: {
    size: 0.2,
    corners: (w, h, s) => [[0, h * 0.3], [w - s, h * 0.3], [w - s, 0], [w, h / 2], [w - s, h], [w - s, h * 0.7], [0, h * 0.7]],
  },
  doubleArrow: {
    size: 0.2,
    corners: (w, h, s) => [
      [0, h / 2], [s, 0], [s, h * 0.3], [w - s, h * 0.3], [w - s, 0],
      [w, h / 2], [w - s, h], [w - s, h * 0.7], [s, h * 0.7], [s, h],
    ],
  },
};

const cylinder: Drawing = {
  size: 15,
  outline: (c, w, h, s) => {
    c.moveTo(0, s);
    c.arcTo(w / 2, s, 0, false, true, w / 2, 0);
    c.arcTo(w / 2, s, 0, false, true, w, s);
    c.lineTo(w, h - s);
    c.arcTo(w / 2, s, 0, false, true, w / 2, h);
    c.arcTo(w / 2, s, 0, false, true, 0, h - s);
    c.close();
  },
  lines: (c, w, _h, s) => {
    c.moveTo(w, s);
    c.arcTo(w / 2, s, 0, false, true, w / 2, 2 * s);
    c.arcTo(w / 2, s, 0, false, true, 0, s);
  },
};

const process: Drawing = {
  size: 0.1,
  outline: box,
  lines: (c, w, h, s) => {
    line(c, [s, 0], [s, h]);
    line(c, [w - s, 0], [w - s, h]);
  },
};

const note: Drawing = {
  size: 30,
  outline: polygon((w, h, s) => [[0, 0], [w - s, 0], [w, s], [w, h], [0, h]]),
  lines: (c, w, _h, s) => line(c, [w - s, 0], [w - s, s], [w, s]),
};

const DRAWINGS: Record<string, Drawing> = {
  ...Object.fromEntries(
    Object.entries(POLYGONS).map(([name, { size, corners }]) => [name, { size, outline: polygon(corners) }]),
  ),
  process,
  process2: process,
  cylinder2: cylinder,
  cylinder3: cylinder,
  datastore: cylinder,
  note,
  note2: note,
  document: {
    size: 0.3,
    outline: (c, w, h, s) => {
      line(c, [0, 0], [w, 0], [w, h - s / 2]);
      c.quadTo(w * 0.75, h - s * 1.4, w / 2, h - s / 2);
      c.quadTo(w / 4, h + s * 0.4, 0, h - s / 2);
      c.close();
    },
  },
  tape: {
    size: 0.4,
    outline: (c, w, h, s) => {
      c.moveTo(0, s / 2);
      c.quadTo(w / 4, s * 1.4, w / 2, s / 2);
      c.quadTo(w * 0.75, -s * 0.4, w, s / 2);
      c.lineTo(w, h - s / 2);
      c.quadTo(w * 0.75, h - s * 1.4, w / 2, h - s / 2);
      c.quadTo(w / 4, h + s * 0.4, 0, h - s / 2);
      c.close();
    },
  },
  umlActor: {
    outline: (c, w, h) => c.ellipse(w / 4, 0, w / 2, h / 4),
    lines: (c, w, h) => {
      line(c, [w / 2, h / 4], [w / 2, (h * 2) / 3]);
      line(c, [0, h / 3], [w, h / 3]);
      line(c, [0, h], [w / 2, (h * 2) / 3], [w, h]);
    },
  },
  internalStorage: {
    size: 20,
    outline: box,
    lines: (c, w, h, s) => {
      line(c, [0, s], [w, s]);
      line(c, [s, 0], [s, h]);
    },
  },
  cube: {
    size: 20,
    outline: polygon((w, h, s) => [[0, 0], [w - s, 0], [w, s], [w, h], [s, h], [0, h - s]]),
    lines: (c, w, h, s) => {
      line(c, [s, h], [s, s], [0, 0]);
      line(c, [s, s], [w, s]);
    },
  },
  folder: { size: 0.15, outline: polygon((w, h, s) => [[0, 0], [w / 3, 0], [w / 3, s], [w, s], [w, h], [0, h]]) },
  callout: {
    size: 30,
    outline: polygon((w, h, s) => [[0, 0], [w, 0], [w, h - s], [w / 2 + 20, h - s], [w / 2, h], [w / 2, h - s], [0, h - s]]),
  },
  delay: {
    outline: (c, w, h) => {
      const round = Math.min(w, h / 2);
      line(c, [0, 0], [w - round, 0]);
      c.quadTo(w, 0, w, h / 2);
      c.quadTo(w, h, w - round, h);
      c.lineTo(0, h);
      c.close();
    },
  },
  display: {
    size: 0.25,
    outline: (c, w, h, s) => {
      const round = Math.min(w, h / 2);
      line(c, [0, h / 2], [s, 0], [w - round, 0]);
      c.quadTo(w, 0, w, h / 2);
      c.quadTo(w, h, w - round, h);
      c.lineTo(s, h);
      c.close();
    },
  },
  dataStorage: {
    size: 0.1,
    outline: (c, w, h, s) => {
      line(c, [s, 0], [w, 0]);
      c.quadTo(w - s * 2, h / 2, w, h);
      c.lineTo(s, h);
      c.quadTo(-s, h / 2, s, 0);
      c.close();
    },
  },
};

/** The same picture under another name. */
export const SAME_AS: Record<string, string> = {
  'mxgraph.flowchart.decision': 'rhombus',
  'mxgraph.flowchart.start_1': 'ellipse',
  'mxgraph.flowchart.start_2': 'ellipse',
  'mxgraph.flowchart.on-page_reference': 'ellipse',
  'mxgraph.flowchart.process': 'rectangle',
  'mxgraph.flowchart.predefined_process': 'process',
  'mxgraph.flowchart.document': 'document',
  'mxgraph.flowchart.data': 'parallelogram',
  'mxgraph.flowchart.database': 'cylinder3',
  'mxgraph.flowchart.preparation': 'hexagon',
  'mxgraph.flowchart.manual_input': 'manualInput',
  'mxgraph.flowchart.delay': 'delay',
  'mxgraph.flowchart.display': 'display',
  'mxgraph.flowchart.stored_data': 'dataStorage',
  'mxgraph.flowchart.off-page_reference': 'offPageConnector',
  flexArrow: 'arrowConnector',
  link: 'connector',
  table: 'swimlane',
  ext: 'rectangle',
  rect: 'rectangle',
  square: 'rectangle',
  circle: 'ellipse',
};

/** `size` may be a share of the length it shortens, also for older files. */
function sizeIn(style: Style, preset: number, w: number, h: number, upright: boolean): number {
  const size = Number(style.size ?? preset);
  const length = upright ? h : w;
  return Math.max(0, Math.min(size < 1 || (size === 1 && preset < 1) ? size * length : size, length));
}

/** Where `size` is a height and not a width. */
const UPRIGHT = new Set(['document', 'tape', 'cylinder2', 'cylinder3', 'datastore', 'offPageConnector', 'manualInput', 'folder', 'callout']);

class DrawioShape extends Shape {
  override paintVertexShape(c: AbstractCanvas2D, x: number, y: number, w: number, h: number) {
    const style = (this.style ?? {}) as Style;
    const name = String(style.shape);
    const drawing = DRAWINGS[name]!;
    const size = sizeIn(style, drawing.size ?? 0, w, h, UPRIGHT.has(name));
    c.translate(x, y);
    c.begin();
    drawing.outline(c, w, h, size);
    c.fillAndStroke();
    if (!drawing.lines) return;
    c.setShadow(false);
    c.begin();
    drawing.lines(c, w, h, size);
    c.stroke();
  }
}

/** A box of which only some sides have a line, as used in tables. */
class PartialRectangle extends Shape {
  override paintVertexShape(c: AbstractCanvas2D, x: number, y: number, w: number, h: number) {
    const style = (this.style ?? {}) as Style;
    c.rect(x, y, w, h);
    c.fill();
    const sides: [string, Corner, Corner][] = [
      ['top', [0, 0], [w, 0]],
      ['right', [w, 0], [w, h]],
      ['bottom', [0, h], [w, h]],
      ['left', [0, 0], [0, h]],
    ];
    c.begin();
    for (const [side, [x1, y1], [x2, y2]] of sides) {
      if (Number(style[side] ?? 1)) line(c, [x + x1, y + y1], [x + x2, y + y2]);
    }
    c.stroke();
  }
}

/** Where a line from outside to the centre meets the outline. */
const polygonPerimeter =
  ({ size, corners }: (typeof POLYGONS)[string]): PerimeterFunction =>
  (bounds, vertex, next, orthogonal) => {
    const { x, y, width, height } = bounds;
    const length = sizeIn(vertex.style as Style, size, width, height, false);
    const points = corners(width, height, length).map(([dx, dy]) => new Point(x + dx, y + dy));
    const centre = new Point(x + width / 2, y + height / 2);
    // A line that arrives straight stays straight.
    if (orthogonal && next.x > x && next.x < x + width) centre.x = next.x;
    else if (orthogonal && next.y > y && next.y < y + height) centre.y = next.y;
    let best = centre;
    let nearest = Infinity;
    points.forEach((from, at) => {
      const to = points[(at + 1) % points.length]!;
      const met = crossing(centre, next, from, to);
      const distance = met ? (met.x - next.x) ** 2 + (met.y - next.y) ** 2 : Infinity;
      if (met && distance < nearest) [best, nearest] = [met, distance];
    });
    return best;
  };

function crossing(a: Point, b: Point, c: Point, d: Point): Point | null {
  const across = (b.x - a.x) * (d.y - c.y) - (b.y - a.y) * (d.x - c.x);
  if (Math.abs(across) < 1e-9) return null;
  const along = ((c.x - a.x) * (d.y - c.y) - (c.y - a.y) * (d.x - c.x)) / across;
  const side = ((c.x - a.x) * (b.y - a.y) - (c.y - a.y) * (b.x - a.x)) / across;
  if (along < 0 || along > 1 || side < 0 || side > 1) return null;
  return new Point(a.x + along * (b.x - a.x), a.y + along * (b.y - a.y));
}

/** Ends of lines in entity-relationship diagrams, drawn from the tip inwards. */
const relation =
  (parts: ('one' | 'many' | 'zero')[]): MarkerFactoryFunction =>
  (canvas, _shape, _type, tip, unitX, unitY, size, _source, strokeWidth) => {
    const length = size + strokeWidth;
    const at = (along: number, side: number): Corner => [
      tip.x - unitX * along * length - unitY * side * length,
      tip.y - unitY * along * length + unitX * side * length,
    ];
    const start = tip.clone();
    return () => {
      const move = (along: number, side: number): Corner => {
        const [x, y] = at(along, side);
        return [x + start.x - tip.x, y + start.y - tip.y];
      };
      canvas.begin();
      parts.forEach((part, index) => {
        if (part === 'one') line(canvas, move(0.6 + index * 0.4, -0.5), move(0.6 + index * 0.4, 0.5));
        if (part === 'many') line(canvas, move(0, -0.5), move(1, 0), move(0, 0.5));
      });
      canvas.stroke();
      if (parts.includes('zero')) {
        const [x, y] = move(1.4, 0);
        canvas.ellipse(x - length * 0.35, y - length * 0.35, length * 0.7, length * 0.7);
        canvas.stroke();
      }
    };
  };

let ready = false;

export function registerShapes() {
  if (ready) return;
  ready = true;
  registerDefaultStyleElements();
  for (const name of Object.keys(DRAWINGS)) ShapeRegistry.add(name, DrawioShape);
  ShapeRegistry.add('partialRectangle', PartialRectangle);
  for (const name of ['parallelogram', 'trapezoid', 'step']) {
    PerimeterRegistry.add(`${name}Perimeter`, polygonPerimeter(POLYGONS[name]!));
  }
  PerimeterRegistry.add('hexagonPerimeter2', polygonPerimeter(POLYGONS.hexagon!));
  EdgeMarkerRegistry.add('ERone', relation(['one']));
  EdgeMarkerRegistry.add('ERmandOne', relation(['one', 'one']));
  EdgeMarkerRegistry.add('ERmany', relation(['many']));
  EdgeMarkerRegistry.add('ERoneToMany', relation(['many', 'one']));
  EdgeMarkerRegistry.add('ERzeroToOne', relation(['one', 'zero']));
  EdgeMarkerRegistry.add('ERzeroToMany', relation(['many', 'zero']));
}

/** Whether a shape is drawn as intended and not as a mere rectangle. */
export const isKnown = (shape: string) => Boolean(ShapeRegistry.get(shape));
