/** Reads the files of draw.io (diagrams.net) into plain data. */

export interface Point {
  x: number;
  y: number;
}

export interface Box extends Point {
  width: number;
  height: number;
}

export interface Cell {
  id: string;
  parent: string | null;
  kind: 'vertex' | 'edge' | 'layer';
  /** HTML if the style says so, otherwise plain text. */
  label: string;
  style: Record<string, string>;
  source: string | null;
  target: string | null;
  box: Box;
  /** The position is a share of the parent, used for labels on lines. */
  relative: boolean;
  points: Point[];
  sourcePoint: Point | null;
  targetPoint: Point | null;
  offset: Point | null;
  hidden: boolean;
  /** Only the title is shown, not what is inside. */
  collapsed: boolean;
}

export interface Page {
  id: string;
  name: string;
  background: string | null;
  cells: Cell[];
}

/** The content is not a diagram, or a damaged one. */
export class NotADiagram extends Error {}

export async function readPages(xml: string): Promise<Page[]> {
  const root = parse(xml);
  if (root.tagName === 'svg') {
    // A picture that carries its own diagram.
    const inside = root.getAttribute('content');
    if (!inside) throw new NotADiagram('no diagram in the picture');
    return readPages(inside);
  }
  if (root.tagName === 'mxGraphModel') return [readModel(root, '', '')];
  if (root.tagName !== 'mxfile') throw new NotADiagram(root.tagName);
  const pages: Page[] = [];
  for (const diagram of children(root, 'diagram')) {
    const model = children(diagram, 'mxGraphModel')[0] ?? parse(await unpack(diagram.textContent ?? ''));
    pages.push(readModel(model, diagram.getAttribute('id') ?? '', diagram.getAttribute('name') ?? ''));
  }
  return pages;
}

function parse(xml: string): Element {
  const root = new DOMParser().parseFromString(xml, 'text/xml').documentElement;
  if (root.tagName === 'parsererror' || root.getElementsByTagName('parsererror').length) {
    throw new NotADiagram('no valid XML');
  }
  return root;
}

const children = (element: Element, name: string) => [...element.children].filter((child) => child.tagName === name);

/** Older files hold each page as Base64 of compressed, percent-encoded XML. */
async function unpack(text: string): Promise<string> {
  try {
    const bytes = Uint8Array.from(atob(text.trim()), (letter) => letter.charCodeAt(0));
    const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw'));
    return decodeURIComponent(await new Response(stream).text());
  } catch (error) {
    throw new NotADiagram(String(error));
  }
}

function readModel(model: Element, id: string, name: string): Page {
  const root = children(model, 'root')[0];
  const cells: Cell[] = [];
  for (const element of root ? [...root.children] : []) {
    // Cells with extra data are wrapped; the wrapper has the id and the label.
    const wrapped = element.tagName !== 'mxCell';
    const cell = wrapped ? children(element, 'mxCell')[0] : element;
    if (!cell) continue;
    const parent = cell.getAttribute('parent');
    // The one cell without a parent only holds the layers.
    if (parent === null) continue;
    cells.push(readCell(cell, element.getAttribute('id') ?? '', parent, element.getAttribute(wrapped ? 'label' : 'value') ?? ''));
  }
  const background = model.getAttribute('background');
  return { id, name, background: background && background !== 'none' ? background : null, cells };
}

function readCell(cell: Element, id: string, parent: string, label: string): Cell {
  const geometry = children(cell, 'mxGeometry')[0];
  const named = (name: string) => {
    const found = geometry && children(geometry, 'mxPoint').find((point) => point.getAttribute('as') === name);
    return found ? readPoint(found) : null;
  };
  const list = geometry && children(geometry, 'Array').find((item) => item.getAttribute('as') === 'points');
  const flag = (name: string) => cell.getAttribute(name) === '1';
  return {
    id,
    parent,
    kind: flag('edge') ? 'edge' : flag('vertex') ? 'vertex' : 'layer',
    label,
    style: readStyle(cell.getAttribute('style') ?? ''),
    source: cell.getAttribute('source'),
    target: cell.getAttribute('target'),
    box: { ...readPoint(geometry), width: number(geometry, 'width'), height: number(geometry, 'height') },
    relative: geometry?.getAttribute('relative') === '1',
    points: list ? [...list.children].map(readPoint) : [],
    sourcePoint: named('sourcePoint'),
    targetPoint: named('targetPoint'),
    offset: named('offset'),
    hidden: cell.getAttribute('visible') === '0',
    collapsed: flag('collapsed'),
  };
}

const number = (element: Element | undefined, name: string) => Number(element?.getAttribute(name) ?? 0) || 0;
const readPoint = (element: Element | undefined): Point => ({ x: number(element, 'x'), y: number(element, 'y') });

/** `ellipse;html=1;fillColor=#fff` — a word without a value names a preset. */
export function readStyle(text: string): Record<string, string> {
  const style: Record<string, string> = {};
  for (const part of text.split(';')) {
    if (!part) continue;
    const at = part.indexOf('=');
    if (at < 0) style[part] = '';
    else style[part.slice(0, at)] = part.slice(at + 1);
  }
  return style;
}

/** The diagram a PNG of draw.io carries in its text chunks, if there is one. */
export async function xmlInPng(bytes: Uint8Array): Promise<string | null> {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const latin = new TextDecoder('latin1');
  // The signature takes eight bytes. A chunk is: length, name, data, checksum.
  for (let at = 8; at + 12 <= bytes.length; ) {
    const length = view.getUint32(at);
    const name = latin.decode(bytes.subarray(at + 4, at + 8));
    const data = bytes.subarray(at + 8, at + 8 + length);
    const end = data.indexOf(0);
    if ((name === 'tEXt' || name === 'zTXt') && latin.decode(data.subarray(0, end)) === 'mxfile') {
      if (name === 'tEXt') return decodeURIComponent(latin.decode(data.subarray(end + 1)));
      const packed = new Blob([data.slice(end + 2)]).stream();
      return decodeURIComponent(await new Response(packed.pipeThrough(new DecompressionStream('deflate'))).text());
    }
    at += length + 12;
  }
  return null;
}
