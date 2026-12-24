import {
  BaseGraph,
  Cell as GraphCell,
  Geometry,
  Point as GraphPoint,
  Rectangle,
  SvgCanvas2D,
  type CellState,
} from '@maxgraph/core';
import type { Change } from './compare';
import type { Box, Cell, Page } from './read';
import { escapeXml, labelOf, placeOfLabel } from './labels';
import { isKnown, registerShapes } from './shapes';
import { PAPER, styleOf } from './styles';

export interface Drawing {
  /** The area that everything fits in. */
  bounds: Box;
  /** Shapes from libraries that are not built in and appear as rectangles. */
  simplified: number;
  /** A picture on its own, to be shown with `<img>`: nothing in it can run. */
  svg: (frame: Box) => string;
}

/* Fixed like the paper they are drawn on. */
const MARKS: Record<Change['type'], { colour: string; sign: string }> = {
  added: { colour: '#0a7a3f', sign: '+' },
  removed: { colour: '#c0203f', sign: '−' },
  changed: { colour: '#a85a00', sign: '~' },
};

export function drawPage(page: Page, changes: Change[]): Drawing {
  registerShapes();
  const cells = new Map(page.cells.map((cell) => [cell.id, cell]));
  const graph = buildGraph(page);
  const states: CellState[] = [];
  const collect = (cell: GraphCell) => {
    const state = graph.view.getState(cell);
    if (state && cell.id && cells.get(cell.id)?.kind !== 'layer' && cells.has(cell.id)) states.push(state);
    cell.children.forEach(collect);
  };
  collect(graph.getDataModel().getRoot()!);

  const marks = new Map(changes.map((change) => [change.id, change.type]));
  const names = states.map((state) => String(state.style.shape));
  const simplified = states.filter((state, at) => {
    const lostPicture = cells.get(state.cell.id!)?.style.image !== undefined && !state.style.image;
    return !isKnown(names[at]!) || lostPicture;
  }).length;
  return {
    bounds: boundsOf(states, cells),
    simplified,
    svg: (frame) => write(states, cells, marks, frame, page.background),
  };
}

/** Uses the library only to place things. Nothing is added to the window. */
function buildGraph(page: Page): BaseGraph {
  const graph = new BaseGraph({ container: document.createElement('div'), plugins: [] });
  graph.view.rendering = false;
  const model = graph.getDataModel();
  const made = new Map<string, GraphCell>();
  for (const cell of page.cells) {
    const { box } = cell;
    const geometry = new Geometry(box.x, box.y, box.width, box.height);
    geometry.relative = cell.relative || cell.kind === 'edge';
    geometry.points = cell.points.length ? cell.points.map(({ x, y }) => new GraphPoint(x, y)) : null;
    if (cell.sourcePoint) geometry.setTerminalPoint(new GraphPoint(cell.sourcePoint.x, cell.sourcePoint.y), true);
    if (cell.targetPoint) geometry.setTerminalPoint(new GraphPoint(cell.targetPoint.x, cell.targetPoint.y), false);
    if (cell.offset) geometry.offset = new GraphPoint(cell.offset.x, cell.offset.y);
    const item = new GraphCell(null, cell.kind === 'layer' ? null : geometry, cell.kind === 'layer' ? {} : styleOf(cell));
    item.setId(cell.id);
    item.setVertex(cell.kind === 'vertex');
    item.setEdge(cell.kind === 'edge');
    item.setVisible(!cell.hidden);
    item.setCollapsed(cell.collapsed);
    made.set(cell.id, item);
  }
  const root = new GraphCell();
  for (const cell of page.cells) {
    const item = made.get(cell.id)!;
    const parent = cell.parent === null ? undefined : made.get(cell.parent);
    (parent && parent !== item ? parent : root).insert(item);
    if (cell.kind !== 'edge') continue;
    // A line to something that is gone ends where the file says.
    item.setTerminal((cell.source && made.get(cell.source)) || null, true);
    item.setTerminal((cell.target && made.get(cell.target)) || null, false);
  }
  model.setRoot(root);
  graph.view.validate();
  return graph;
}

function boundsOf(states: CellState[], cells: Map<string, Cell>): Box {
  let [left, top, right, bottom] = [Infinity, Infinity, -Infinity, -Infinity];
  const include = (x: number, y: number) => {
    left = Math.min(left, x);
    top = Math.min(top, y);
    right = Math.max(right, x);
    bottom = Math.max(bottom, y);
  };
  for (const state of states) {
    if (state.cell.isEdge()) {
      for (const point of state.absolutePoints) if (point) include(point.x, point.y);
      continue;
    }
    include(state.x, state.y);
    include(state.x + state.width, state.y + state.height);
    const label = cells.get(state.cell.id!)?.label;
    const place = label && placeOfLabel(state);
    // Labels beside the shape. Their height is an estimate.
    if (place && place.outside) {
      include(place.x, place.y);
      include(place.x + place.width, place.y + (place.y >= state.y + state.height ? 24 : place.height));
    }
  }
  if (left > right) return { x: 0, y: 0, width: 200, height: 80 };
  return { x: left, y: top, width: right - left, height: bottom - top };
}

const SVG = 'http://www.w3.org/2000/svg';

function write(
  states: CellState[],
  cells: Map<string, Cell>,
  marks: Map<string, Change['type']>,
  frame: Box,
  background: string | null,
): string {
  const picture = document.implementation.createDocument(SVG, 'svg');
  const root = picture.documentElement as unknown as SVGSVGElement;
  const canvas = new SvgCanvas2D(root, false);
  canvas.createElement = (name) => quiet(picture.createElementNS(SVG, name) as SVGElement);
  canvas.setShadowAlpha(0.25);
  const texts: string[] = [];
  const badges: string[] = [];
  for (const state of states) {
    const cell = cells.get(state.cell.id!)!;
    const mark = marks.get(cell.id);
    if (mark) {
      root.append(picture.importNode(highlight(state, mark), true));
      badges.push(badge(state, mark));
    }
    paintShape(state, canvas);
    if (cell.label && !Number(state.style.noLabel ?? 0)) {
      // Written as text in the end: labels lie above their own shape only.
      const slot = picture.createElementNS(SVG, 'g');
      slot.setAttribute('id', `label-${texts.length}`);
      root.append(slot);
      texts.push(labelOf(cell, state));
    }
  }
  const drawn = [...root.childNodes].map((node) => new XMLSerializer().serializeToString(node)).join('');
  const filled = drawn.replace(/<g[^>]* id="label-(\d+)"[^>]*(\/>|><\/g>)/g, (_whole, at: string) => texts[Number(at)]!);
  const { x, y, width, height } = frame;
  const content = filled.replaceAll(' data-style="', ' style="');
  const colour = background ? escapeXml(background.replace(/^light-dark\(\s*([^,]+),.*$/, '$1')) : PAPER;
  return (
    `<svg xmlns="${SVG}" xmlns:xlink="http://www.w3.org/1999/xlink" width="${width}" height="${height}" ` +
    `viewBox="${x} ${y} ${width} ${height}" style="color-scheme:light">` +
    `<rect x="${x}" y="${y}" width="${width}" height="${height}" fill="${colour}"/>${content}${badges.join('')}</svg>`
  );
}

/**
 * This window forbids styles inside attributes, and complains about each one
 * even where nothing is shown. They wait under another name until the picture
 * is written, which has no such rule.
 */
function quiet(element: SVGElement): SVGElement {
  const set = element.setAttribute.bind(element);
  element.setAttribute = (name, value) => set(name === 'style' ? 'data-style' : name, value);
  return element;
}

function paintShape(state: CellState, canvas: SvgCanvas2D) {
  const renderer = state.view.graph.cellRenderer;
  if (!isKnown(String(state.style.shape))) {
    state.style = { ...state.style, shape: state.cell.isEdge() ? 'connector' : 'rectangle' };
  }
  const shape = renderer.createShape(state);
  state.shape = shape;
  renderer.configureShape(state);
  if (state.cell.isEdge()) shape.points = state.absolutePoints;
  else shape.bounds = new Rectangle(state.x, state.y, state.width, state.height);
  shape.scale = 1;
  // Asks for the bounds of its path otherwise, which only a window knows.
  shape.pointerEvents = false;
  if (state.cell.isEdge()) shape.bounds = new Rectangle(state.x, state.y, state.width, state.height);
  canvas.save();
  shape.beforePaint(canvas);
  shape.paint(canvas);
  shape.afterPaint(canvas);
  canvas.restore();
}

/** A soft ring below what is new, gone or different. */
function highlight(state: CellState, type: Change['type']): SVGElement {
  const { colour } = MARKS[type];
  const edge = state.cell.isEdge();
  const mark = document.createElementNS(SVG, edge ? 'polyline' : 'rect');
  mark.setAttribute('stroke', colour);
  mark.setAttribute('stroke-opacity', edge ? '0.35' : '0.9');
  mark.setAttribute('stroke-width', edge ? '10' : '2.5');
  mark.setAttribute('stroke-linejoin', 'round');
  mark.setAttribute('fill', edge ? 'none' : colour);
  mark.setAttribute('fill-opacity', '0.14');
  if (edge) {
    const points = state.absolutePoints.filter((point) => point !== null);
    mark.setAttribute('points', points.map((point) => `${point.x},${point.y}`).join(' '));
  } else {
    const gap = 7;
    mark.setAttribute('x', String(state.x - gap));
    mark.setAttribute('y', String(state.y - gap));
    mark.setAttribute('width', String(state.width + 2 * gap));
    mark.setAttribute('height', String(state.height + 2 * gap));
    mark.setAttribute('rx', '8');
    if (type === 'removed') mark.setAttribute('stroke-dasharray', '7 5');
  }
  return mark;
}

/** The sign says the same as the colour, for everyone who cannot tell them apart. */
function badge(state: CellState, type: Change['type']): string {
  const { colour, sign } = MARKS[type];
  const points = state.absolutePoints.filter((point) => point !== null);
  const middle = points[Math.floor(points.length / 2)];
  const before = points[Math.floor(points.length / 2) - 1];
  const [x, y] =
    state.cell.isEdge() && middle && before
      ? [(middle.x + before.x) / 2 + 14, (middle.y + before.y) / 2 + 14]
      : [state.x - 7, state.y - 7];
  return (
    `<circle cx="${x}" cy="${y}" r="9" fill="${colour}"/>` +
    `<text x="${x}" y="${y + 5}" text-anchor="middle" font-family="sans-serif" font-size="15" ` +
    `font-weight="700" fill="${PAPER}">${sign}</text>`
  );
}
