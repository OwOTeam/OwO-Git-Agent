import type { Block } from '../blocks';
import { ALIKE, align, type Row } from '../align';
import { likeness } from '../words';
import { imageTag, join, lookOf, makeBlock, readGraphics, tableOf, type OfficeText, type Piece, type Section } from './content';
import { Package, attribute, escapeHtml, kid, kids } from './package';

type Relations = Awaited<ReturnType<Package['relations']>>;

/** Reads the slides of a presentation with their notes. */
export async function readSlides(blob: Blob): Promise<OfficeText> {
  const source = await Package.open(blob);
  const main = await source.main();
  const [root, relations] = [await source.xml(main), await source.relations(main)];
  const sections: Section[] = [];
  for (const item of kids(kid(root, 'sldIdLst'), 'sldId')) {
    // Both ids are called "id"; the one with a prefix points to the slide.
    const link = [...item.attributes].find((entry) => entry.prefix && entry.localName === 'id')?.value;
    const part = link && relations.get(link)?.target;
    const slide = part ? await source.xml(part) : null;
    if (!part || !slide) continue;
    const reader = new SlideReader(source, part, await source.relations(part));
    sections.push({
      id: item.getAttribute('id') ?? part,
      kind: 'slide',
      number: sections.length + 1,
      hidden: attribute(slide, 'show') === '0',
      blocks: await reader.read(slide),
      look: lookOf(slide),
    });
  }
  return { sections, picture: (name) => source.picture(name), tracked: false };
}

/** Words that PowerPoint fills in itself. */
const AUTOMATIC = new Set(['sldNum', 'dt', 'ftr', 'hdr']);

class SlideReader {
  constructor(
    private readonly source: Package,
    private readonly part: string,
    private readonly relations: Relations,
  ) {}

  async read(slide: Element): Promise<Block[]> {
    const shapes = kid(slide, 'cSld', 'spTree');
    const titles: Block[] = [];
    const others: Block[] = [];
    await this.shapes(shapes, titles, others);
    return [...titles, ...others, ...(await this.notes())];
  }

  private async shapes(parent: Element | undefined, titles: Block[], others: Block[]) {
    for (const element of parent?.children ?? []) {
      const { localName: name } = element;
      if (name === 'grpSp') await this.shapes(element, titles, others);
      else if (name === 'AlternateContent') await this.shapes(kid(element, 'Choice') ?? kid(element, 'Fallback'), titles, others);
      else if (name === 'pic') others.push(...this.picture(element));
      else if (name === 'graphicFrame') others.push(...(await this.frame(element)));
      else if (name === 'sp' || name === 'cxnSp') {
        const holder = kid(element, 'nvSpPr', 'nvPr', 'ph');
        const type = holder && (attribute(holder, 'type') ?? 'body');
        if (type && AUTOMATIC.has(type)) continue;
        const title = type === 'title' || type === 'ctrTitle';
        const blocks = this.text(kid(element, 'txBody'), { title, list: type === 'body' || type === 'obj' });
        (title ? titles : others).push(...blocks);
      }
    }
  }

  private text(body: Element | undefined, { title = false, list = false } = {}): Block[] {
    const counts: number[] = [];
    return kids(body, 'p').flatMap((paragraph) => {
      const html = this.line(paragraph);
      if (!html.replace(/<[^>]*>/g, '').trim()) return [];
      const look = kid(paragraph, 'pPr');
      const level = Number(attribute(look, 'lvl') ?? 0);
      const numbered = kid(look, 'buAutoNum');
      const dotted = kid(look, 'buChar') ?? kid(look, 'buBlip');
      counts.length = level + (numbered ? 1 : 0);
      if (numbered) counts[level] = (counts[level] ?? Number(attribute(numbered, 'startAt') ?? 1) - 1) + 1;
      const label = title || kid(look, 'buNone') ? undefined : numbered ? `${counts[level]}.` : dotted || list ? '•' : undefined;
      return [makeBlock(this.source, title ? `<h3>${html}</h3>` : `<p>${html}</p>`, { label, indent: level })];
    });
  }

  private line(paragraph: Element): string {
    const pieces: Piece[] = [];
    for (const child of paragraph.children) {
      if (child.localName === 'br') pieces.push({ html: '<br>', tags: [] });
      if (child.localName !== 'r' && child.localName !== 'fld') continue;
      const look = kid(child, 'rPr');
      const on = (name: string) => ['1', 'true'].includes(attribute(look, name) ?? '');
      const tags = [
        on('b') && 'b',
        on('i') && 'i',
        !['none', null].includes(attribute(look, 'u')) && 'u',
        !['noStrike', null].includes(attribute(look, 'strike')) && 's',
        Number(attribute(look, 'baseline') ?? 0) > 0 && 'sup',
        Number(attribute(look, 'baseline') ?? 0) < 0 && 'sub',
      ].filter((tag): tag is string => Boolean(tag));
      const text = escapeHtml(kid(child, 't')?.textContent ?? '');
      const link = attribute(kid(look, 'hlinkClick'), 'id');
      const target = link ? this.relations.get(link) : undefined;
      pieces.push({ html: target?.external ? `<a href="${escapeHtml(target.target)}">${text}</a>` : text, tags });
    }
    return join(pieces);
  }

  private picture(element: Element): Block[] {
    const id = attribute(kid(element, 'blipFill', 'blip'), 'embed');
    const target = id ? this.relations.get(id) : undefined;
    if (!target || target.external) return [];
    const description = attribute(kid(element, 'nvPicPr', 'cNvPr'), 'descr') ?? '';
    return [makeBlock(this.source, `<p>${imageTag(target.target, description)}</p>`)];
  }

  private async frame(element: Element): Promise<Block[]> {
    const table = kid(element, 'graphic', 'graphicData', 'tbl');
    if (!table) return readGraphics(this.source, this.part, element);
    const rows = kids(table, 'tr').map((row) => {
      const cells = kids(row, 'tc').flatMap((cell) => {
        // Covered by a wider neighbour.
        if (attribute(cell, 'hMerge') === '1') return [];
        const span = Number(attribute(cell, 'gridSpan') ?? 1);
        const text = kids(kid(cell, 'txBody'), 'p').map((line) => this.line(line)).join('<br>');
        return [`<td${span > 1 ? ` colspan="${span}"` : ''}>${text}</td>`];
      });
      return cells;
    });
    return [makeBlock(this.source, tableOf(rows))];
  }

  /** What the speaker wrote below the slide. */
  private async notes(): Promise<Block[]> {
    const target = [...this.relations.values()].find((relation) => relation.type === 'notesSlide')?.target;
    const root = target ? await this.source.xml(target) : null;
    const bodies = kids(kid(root, 'cSld', 'spTree'), 'sp').filter(
      (shape) => attribute(kid(shape, 'nvSpPr', 'nvPr', 'ph'), 'type') === 'body',
    );
    const blocks = bodies.flatMap((shape) => this.text(kid(shape, 'txBody')));
    return blocks.map((block) => ({ ...block, key: `note:${block.key}`, mark: 'note' }));
  }
}

const keyOf = (section: Section) => section.blocks.map((block) => block.key).join('\n') + (section.hidden ? '\nhidden' : '');
const wordsOf = (section: Section) => section.blocks.map((block) => block.html.replace(/<[^>]*>/g, ' ')).join(' ');

export interface SectionPair {
  type: Row<Section>['type'] | 'moved' | 'look';
  before?: Section;
  after?: Section;
}

/**
 * PowerPoint keeps the id of a slide for good, other programs number them anew
 * each time. Slides that did not change show which it was.
 */
function idsAreKept(before: Section[], after: Section[]): boolean {
  const ids = new Map(before.filter((section) => section.blocks.length).map((section) => [keyOf(section), section.id]));
  return after.every((section) => {
    const id = ids.get(keyOf(section));
    return id === undefined || id === section.id;
  });
}

/** Which slide became which, although others were put in, taken out or moved. */
export function pairSlides(before: Section[], after: Section[]): SectionPair[] {
  const texts = new Map([...before, ...after].map((section) => [section, wordsOf(section)]));
  const trusted = idsAreKept(before, after);
  const alike = (one: Section, other: Section) => {
    const words = likeness(texts.get(one)!, texts.get(other)!);
    return trusted && one.id === other.id ? Math.max(words, ALIKE) : words;
  };
  const rows = align(before, after, keyOf, alike).flatMap((row): Row<Section>[] =>
    // Two slides at the same place that have nothing in common are two slides.
    row.type === 'changed' && alike(row.before!, row.after!) < ALIKE
      ? [
          { type: 'removed', before: row.before },
          { type: 'added', after: row.after },
        ]
      : [row],
  );
  const pairs: SectionPair[] = [];
  const gone = rows.filter((row) => row.type === 'removed');
  for (const row of rows) {
    if (row.type === 'same') {
      pairs.push({ ...row, type: row.before!.look === row.after!.look ? 'same' : 'look' });
    } else if (row.type === 'added') {
      // Empty slides are all alike, so they say nothing about moving.
      const from = gone.findIndex((other) => keyOf(other.before!) === keyOf(row.after!) && row.after!.blocks.length > 0);
      if (from < 0) pairs.push(row);
      else pairs.push({ type: 'moved', before: gone.splice(from, 1)[0]!.before, after: row.after });
    } else pairs.push(row);
  }
  const moved = new Set(pairs.filter((pair) => pair.type === 'moved').map((pair) => pair.before));
  return pairs.filter((pair) => pair.type !== 'removed' || !moved.has(pair.before));
}

/** The parts of a text document. Each exists at most once. */
export function pairSections(before: Section[], after: Section[]): SectionPair[] {
  const ids = [...new Set([...before, ...after].map((section) => section.id))];
  return ids.map((id) => {
    const [one, two] = [before, after].map((list) => list.find((section) => section.id === id));
    const type = !one ? 'added' : !two ? 'removed' : keyOf(one) !== keyOf(two) ? 'changed' : one.look !== two.look ? 'look' : 'same';
    return { type, before: one, after: two };
  });
}
