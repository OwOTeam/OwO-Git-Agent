import type { Block } from '../blocks';
import { all, attribute, escapeHtml, kid, kids, type Package } from './package';

/** A part of a document with a heading of its own: a slide, the footnotes. */
export interface Section {
  /** Two versions of the same section are recognised by it. */
  id: string;
  kind: 'body' | 'margins' | 'notes' | 'comments' | 'slide';
  /** Of a slide, counted from one. */
  number?: number;
  /** Left out when the slides are shown. */
  hidden?: boolean;
  blocks: Block[];
  /** Position, size and formatting as text, to notice that only those changed. */
  look: string;
}

export interface OfficeText {
  sections: Section[];
  picture: (part: string) => Promise<Blob>;
  /** Somebody recorded changes. They are shown as if accepted. */
  tracked: boolean;
}

/** A piece of a line with the tags around it, such as `['b', 'i']`. */
export interface Piece {
  html: string;
  tags: string[];
}

/** Office cuts lines into many pieces. Equal neighbours become one again. */
export function join(pieces: Piece[]): string {
  let html = '';
  let open: string[] = [];
  const close = () => open.toReversed().map((tag) => `</${tag}>`).join('');
  for (const piece of pieces) {
    if (!piece.html) continue;
    if (piece.tags.join() !== open.join()) {
      html += close() + piece.tags.map((tag) => `<${tag}>`).join('');
      open = piece.tags;
    }
    html += piece.html;
  }
  return html + close();
}

export const imageTag = (part: string, description: string) =>
  `<img src="${escapeHtml(part)}" alt="${escapeHtml(description)}">`;

/**
 * Cells on lines of their own. Without that, "7" and "12" next to each other
 * would be taken for the word "712" when changes are marked.
 */
export const tableOf = (rows: string[][]) =>
  `<table>${rows.map((cells) => `<tr>${cells.map((cell) => `${cell}\n`).join('')}</tr>`).join('')}</table>`;

/** Pictures are compared by content: Office renames them when it saves. */
export function makeBlock(source: Package, html: string, more: Partial<Block> = {}): Block {
  const key = html.replace(/<img src="([^"]*)"/g, (_whole, part: string) => `<img ${source.sum(part) ?? part}`);
  return { key: `${more.indent ?? 0}${key}`, html, ...more };
}

const NAMED = new Map([
  ['chart', 'chart'],
  ['relIds', 'diagram'],
]);

/** Charts become a table of their numbers, SmartArt a list of its words. */
export async function readGraphics(source: Package, part: string, element: Element): Promise<Block[]> {
  const relations = await source.relations(part);
  const blocks: Block[] = [];
  for (const [name, kind] of NAMED) {
    for (const link of all(element, name)) {
      const id = attribute(link, kind === 'chart' ? 'id' : 'dm');
      const target = id ? relations.get(id)?.target : undefined;
      const root = target ? await source.xml(target) : null;
      if (!root) continue;
      if (kind === 'chart') blocks.push(makeBlock(source, chartTable(root), { mark: 'chart' }));
      else blocks.push(...smartArt(source, root));
    }
  }
  return blocks;
}

function smartArt(source: Package, root: Element): Block[] {
  const texts = all(root, 'pt').map((point) => all(point, 't').map((text) => text.textContent).join(''));
  return texts.filter((text) => text.trim()).map((text) => makeBlock(source, `<p>${escapeHtml(text)}</p>`, { label: '•' }));
}

/** The numbers of a chart as they were when the file was saved. */
function chartTable(root: Element): string {
  const points = (element: Element | undefined) => {
    const values: string[] = [];
    for (const point of element ? all(element, 'pt') : []) {
      values[Number(attribute(point, 'idx')) || 0] = kid(point, 'v')?.textContent ?? '';
    }
    return values;
  };
  const series = all(root, 'ser').map((item) => ({
    name: points(kid(item, 'tx')).join(' ') || (kid(item, 'tx', 'v')?.textContent ?? ''),
    labels: points(kid(item, 'cat') ?? kid(item, 'xVal')),
    values: points(kid(item, 'val') ?? kid(item, 'yVal')),
  }));
  const chart = kids(root, 'chart')[0];
  const title = all(kid(chart, 'title') ?? root.ownerDocument.createElement('none'), 't').map((text) => text.textContent).join('');
  const labels = series.find((item) => item.labels.length)?.labels ?? [];
  const count = Math.max(0, ...series.map((item) => item.values.length));
  const row = (tag: string, cells: string[]) => cells.map((cell) => `<${tag}>${escapeHtml(cell)}</${tag}>`);
  const body = Array.from({ length: count }, (_, at) =>
    row('td', [labels[at] ?? String(at + 1), ...series.map((item) => item.values[at] ?? '')]),
  );
  return `${title ? `<p>${escapeHtml(title)}</p>` : ''}${tableOf([row('th', ['', ...series.map((item) => item.name)]), ...body])}`;
}

/**
 * The XML without what Office changes by itself on every save. What is left
 * differs only if somebody moved, resized or coloured something.
 */
export function lookOf(element: Element): string {
  return new XMLSerializer()
    .serializeToString(element)
    .replace(/<(\w+:)?extLst\b[\s\S]*?<\/(\w+:)?extLst>/g, '')
    .replace(/\s(?:\w+:)?(?:rsid\w*|paraId|textId|dirty|err|lang|altLang|smtClean|noProof|embed|link|id|name)="[^"]*"/g, '')
    .replace(/<\w+:(?:lastRenderedPageBreak|proofErr|bookmarkStart|bookmarkEnd|lang|noProof)\b[^>]*\/>/g, '');
}
