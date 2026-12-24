import type { Cell, Page } from './read';

export type Aspect = 'text' | 'position' | 'size' | 'look' | 'connection' | 'route' | 'group' | 'visibility';

export interface Change {
  id: string;
  type: 'added' | 'removed' | 'changed';
  kind: Cell['kind'];
  /** What is different, for changed cells. */
  aspects: Aspect[];
  before?: Cell;
  after?: Cell;
}

export interface PagePair {
  before?: Page;
  after?: Page;
}

/** Pages belong together by id. Files without ids fall back to the name. */
export function pairPages(before: Page[], after: Page[]): PagePair[] {
  const left = [...before];
  const take = (page: Page) => {
    let at = left.findIndex((other) => page.id !== '' && other.id === page.id);
    if (at < 0) at = left.findIndex((other) => other.name === page.name);
    return at < 0 ? undefined : left.splice(at, 1)[0];
  };
  const pairs: PagePair[] = after.map((page) => ({ before: take(page), after: page }));
  return [...pairs, ...left.map((page) => ({ before: page }))];
}

/**
 * Compares by meaning, not by text: draw.io writes the same picture in
 * different ways, and a view that was scrolled is no change.
 */
export function comparePages({ before, after }: PagePair): Change[] {
  const old = new Map(before?.cells.map((cell) => [cell.id, cell]));
  const changes: Change[] = [];
  for (const cell of after?.cells ?? []) {
    const previous = old.get(cell.id);
    old.delete(cell.id);
    if (!previous) {
      changes.push({ id: cell.id, type: 'added', kind: cell.kind, aspects: [], after: cell });
      continue;
    }
    const aspects = differences(previous, cell);
    if (aspects.length) {
      changes.push({ id: cell.id, type: 'changed', kind: cell.kind, aspects, before: previous, after: cell });
    }
  }
  for (const cell of old.values()) {
    changes.push({ id: cell.id, type: 'removed', kind: cell.kind, aspects: [], before: cell });
  }
  // An empty layer that comes with every new page says nothing.
  return changes.filter((change) => change.kind !== 'layer' || change.type === 'changed');
}

function differences(before: Cell, after: Cell): Aspect[] {
  const found: Aspect[] = [];
  const check = (aspect: Aspect, one: unknown, other: unknown) => {
    if (JSON.stringify(one) !== JSON.stringify(other)) found.push(aspect);
  };
  check('text', plainText(before.label), plainText(after.label));
  if (!found.length) check('look', before.label, after.label);
  check('position', [before.box.x, before.box.y, before.offset], [after.box.x, after.box.y, after.offset]);
  check('size', [before.box.width, before.box.height], [after.box.width, after.box.height]);
  if (!found.includes('look')) check('look', sorted(before.style), sorted(after.style));
  check('connection', [before.source, before.target], [after.source, after.target]);
  check(
    'route',
    [before.points, before.sourcePoint, before.targetPoint],
    [after.points, after.sourcePoint, after.targetPoint],
  );
  check('group', before.parent, after.parent);
  check('visibility', [before.hidden, before.collapsed], [after.hidden, after.collapsed]);
  return found;
}

const sorted = (style: Record<string, string>) => Object.entries(style).sort(([one], [other]) => (one < other ? -1 : 1));

const ENTITIES: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', nbsp: ' ', '#39': "'" };

/** The words of a label without its formatting. */
export function plainText(label: string): string {
  return label
    .replace(/<(br|\/p|\/div|\/li|\/h\d)\b[^>]*>/gi, ' ')
    .replace(/<[^>]*>/g, '')
    .replace(/&(#?\w+);/g, (whole, name: string) => ENTITIES[name] ?? whole)
    .replace(/\s+/g, ' ')
    .trim();
}

/** The words on a shape, or the names of what a line connects. */
export function nameOf(cell: Cell, page: Page | undefined): string {
  const text = plainText(cell.label);
  if (text || cell.kind !== 'edge') return text;
  const end = (id: string | null) => {
    const other = page?.cells.find((candidate) => candidate.id === id);
    return (other && plainText(other.label)) || '…';
  };
  return cell.source || cell.target ? `${end(cell.source)} → ${end(cell.target)}` : '';
}
