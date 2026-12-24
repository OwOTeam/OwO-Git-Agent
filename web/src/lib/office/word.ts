import type { Block } from '../blocks';
import { imageTag, join, lookOf, makeBlock, readGraphics, tableOf, type OfficeText, type Piece, type Section } from './content';
import { Numbering, hasAny, readStyles, tagsOf, type Style } from './numbers';
import { Package, attribute, escapeHtml, isOn, kid, kids } from './package';

/** Reads what a Word document says, in the order it is read. */
export async function readWord(blob: Blob): Promise<OfficeText> {
  const source = await Package.open(blob);
  const part = await source.main();
  const root = await source.xml(part);
  const relations = await source.relations(part);
  const other = (type: string) => [...relations.values()].filter((relation) => relation.type === type && !relation.external);
  const load = async (type: string) => {
    const target = other(type)[0]?.target;
    return target ? source.xml(target) : null;
  };
  const styleOf = readStyles(await load('styles'));
  const numbering = new Numbering(await load('numbering'));
  const notes = new Map<string, number>();
  const read = async (from: string, element: Element | null | undefined) =>
    new Reader(source, from, await source.relations(from), styleOf, numbering, notes).blocks(element);

  const sections: Section[] = [
    { id: 'body', kind: 'body', blocks: await read(part, kid(root, 'body')), look: root ? lookOf(root) : '' },
  ];
  const add = (kind: Section['kind'], blocks: Block[]) => {
    if (blocks.length) sections.push({ id: kind, kind, blocks, look: '' });
  };
  const margins: Block[] = [];
  for (const { target } of [...other('header'), ...other('footer')]) {
    // Every chapter may have its own, usually with the same words.
    for (const block of await read(target, await source.xml(target))) {
      if (!margins.some((known) => known.key === block.key)) margins.push(block);
    }
  }
  add('margins', margins);
  const below: Block[] = [];
  for (const type of ['footnotes', 'endnotes']) {
    const target = other(type)[0]?.target;
    const list = target ? await source.xml(target) : null;
    for (const note of kids(list, type.slice(0, -1))) {
      const number = notes.get(`${type}:${attribute(note, 'id')}`);
      if (!number) continue;
      const blocks = await read(target!, note);
      below.push(...blocks.map((block, at) => (at ? block : { ...block, label: String(number) })));
    }
  }
  add('notes', below);
  const comments = other('comments')[0]?.target;
  const remarks: Block[] = [];
  for (const comment of kids(comments ? await source.xml(comments) : null, 'comment')) {
    const author = attribute(comment, 'author');
    if (author) remarks.push(makeBlock(source, `<p><strong>${escapeHtml(author)}</strong></p>`));
    remarks.push(...(await read(comments!, comment)));
  }
  add('comments', remarks);
  return {
    sections,
    picture: (name) => source.picture(name),
    tracked: root !== null && hasAny(root, 'ins', 'del', 'moveFrom'),
  };
}

const THROUGH = new Set(['ins', 'moveTo', 'smartTag', 'sdt', 'sdtContent', 'fldSimple', 'customXml', 'bdo', 'dir', 'Choice']);

class Reader {
  private pieces: Piece[] = [];
  /** Drawings and text boxes of the current paragraph. They follow after it. */
  private boxes: Element[] = [];
  private graphics: Element[] = [];

  constructor(
    private readonly source: Package,
    private readonly part: string,
    private readonly relations: Awaited<ReturnType<Package['relations']>>,
    private readonly styleOf: (id: string | null) => Style,
    private readonly numbering: Numbering,
    private readonly notes: Map<string, number>,
  ) {}

  async blocks(element: Element | null | undefined): Promise<Block[]> {
    const found: Block[] = [];
    for (const child of element ? [...element.children] : []) {
      if (child.localName === 'p') found.push(...(await this.paragraph(child)));
      else if (child.localName === 'tbl') found.push(await this.table(child));
      else if (THROUGH.has(child.localName)) found.push(...(await this.blocks(child)));
      else if (child.localName === 'AlternateContent') found.push(...(await this.blocks(kid(child, 'Choice') ?? kid(child, 'Fallback'))));
    }
    return found;
  }

  private async paragraph(element: Element): Promise<Block[]> {
    const saved = { pieces: this.pieces, boxes: this.boxes, graphics: this.graphics };
    [this.pieces, this.boxes, this.graphics] = [[], [], []];
    const look = kid(element, 'pPr');
    const style = this.styleOf(attribute(kid(look, 'pStyle'), 'val'));
    for (const child of element.children) this.inline(child);
    const html = join(this.pieces);
    const found: Block[] = [];
    if (html.replace(/<(?!img)[^>]*>/g, '').trim()) found.push(this.block(html, look, style));
    const [boxes, graphics] = [this.boxes, this.graphics];
    for (const graphic of graphics) found.push(...(await readGraphics(this.source, this.part, graphic)));
    for (const box of boxes) found.push(...(await this.blocks(box)));
    ({ pieces: this.pieces, boxes: this.boxes, graphics: this.graphics } = saved);
    return found;
  }

  private block(html: string, look: Element | undefined, style: Style): Block {
    const own = kid(look, 'numPr');
    const list = own
      ? {
          id: attribute(kid(own, 'numId'), 'val') ?? style.list?.id ?? '',
          level: Number(attribute(kid(own, 'ilvl'), 'val') ?? style.list?.level ?? 0),
        }
      : style.list;
    const label = list && this.numbering.next(list.id, list.level);
    const outline = attribute(kid(look, 'outlineLvl'), 'val');
    const heading = outline !== null && Number(outline) < 9 ? Number(outline) + 1 : style.heading;
    const tag = heading ? `h${Math.min(heading, 6)}` : style.quote ? 'blockquote' : 'p';
    return makeBlock(this.source, `<${tag}>${html}</${tag}>`, { label, indent: label && !heading ? list!.level : 0 });
  }

  private inline(element: Element, base: string[] = []) {
    const { localName: name } = element;
    if (name === 'r') this.run(element, base);
    else if (name === 'hyperlink') this.link(element, base);
    else if (name === 'AlternateContent') {
      const chosen = kid(element, 'Choice') ?? kid(element, 'Fallback');
      for (const child of chosen?.children ?? []) this.inline(child, base);
    } else if (name === 'oMath' || name === 'oMathPara') {
      const text = [...element.getElementsByTagNameNS('*', 't')].map((item) => item.textContent).join('');
      this.pieces.push({ html: escapeHtml(text), tags: ['i'] });
    } else if (THROUGH.has(name)) for (const child of element.children) this.inline(child, base);
    else if (name === 'drawing' || name === 'pict' || name === 'object') this.drawing(element);
  }

  private link(element: Element, base: string[]) {
    const id = attribute(element, 'id');
    const target = id ? this.relations.get(id) : undefined;
    const outside = this.pieces;
    this.pieces = [];
    for (const child of element.children) this.inline(child, base);
    // The colour and the line below say "link" already.
    const inner = join(this.pieces.map((piece) => ({ ...piece, tags: piece.tags.filter((tag) => tag !== 'u') })));
    this.pieces = outside;
    const html = target?.external ? `<a href="${escapeHtml(target.target)}">${inner}</a>` : inner;
    this.pieces.push({ html, tags: [] });
  }

  private run(element: Element, base: string[]) {
    const look = kid(element, 'rPr');
    if (isOn(kid(look, 'vanish'))) return;
    const tags = tagsOf(look, [...this.styleOf(attribute(kid(look, 'rStyle'), 'val')).tags, ...base]);
    for (const child of element.children) {
      const html = this.sign(child);
      if (html !== null) this.pieces.push({ html, tags });
      else this.inline(child, tags);
    }
  }

  /** The text of one element in a run. Null if it is something larger. */
  private sign(element: Element): string | null {
    switch (element.localName) {
      case 't':
        return escapeHtml(element.textContent ?? '');
      case 'tab':
      case 'ptab':
        return '\u2003';
      case 'br':
      case 'cr':
        return attribute(element, 'type') === 'page' ? '' : '<br>';
      case 'noBreakHyphen':
        return '\u2011';
      case 'sym':
        // A letter of a font with pictures, which means nothing elsewhere.
        return '▪';
      case 'footnoteReference':
      case 'endnoteReference': {
        const key = `${element.localName.replace('Reference', 's')}:${attribute(element, 'id')}`;
        const number = this.notes.get(key) ?? this.notes.size + 1;
        this.notes.set(key, number);
        return `<sup>${number}</sup>`;
      }
      case 'rPr':
      case 'instrText':
      case 'delText':
      case 'fldChar':
        return '';
      default:
        return null;
    }
  }

  private drawing(element: Element) {
    const description = attribute([...element.getElementsByTagNameNS('*', 'docPr')][0], 'descr') ?? '';
    const boxes = [...element.getElementsByTagNameNS('*', 'txbxContent')];
    // What is in a text box is read together with its text.
    const own = (name: string) =>
      [...element.getElementsByTagNameNS('*', name)].filter((item) => !boxes.some((box) => box.contains(item)));
    const pictures = [
      ...own('blip').map((item) => attribute(item, 'embed')),
      ...own('imagedata').map((item) => attribute(item, 'id')),
    ];
    for (const id of pictures) {
      const target = id ? this.relations.get(id) : undefined;
      if (target && !target.external) this.pieces.push({ html: imageTag(target.target, description), tags: [] });
    }
    this.boxes.push(...boxes);
    this.graphics.push(element);
  }

  private async table(element: Element): Promise<Block> {
    const rows: string[][] = [];
    for (const row of kids(element, 'tr')) {
      const tag = isOn(kid(row, 'trPr', 'tblHeader')) ? 'th' : 'td';
      const cells: string[] = [];
      for (const cell of kids(row, 'tc')) {
        const look = kid(cell, 'tcPr');
        const span = Number(attribute(kid(look, 'gridSpan'), 'val') ?? 1);
        const inner = await this.blocks(cell);
        const lines = inner.map((block) => `${block.label ? `${escapeHtml(block.label)} ` : ''}${block.html}`);
        // One paragraph needs no space of its own.
        const text = lines.length === 1 ? lines[0]!.replace(/^<p>([\s\S]*)<\/p>$/, '$1') : lines.join('\n');
        cells.push(`<${tag}${span > 1 ? ` colspan="${span}"` : ''}>${text}</${tag}>`);
      }
      rows.push(cells);
    }
    return makeBlock(this.source, tableOf(rows));
  }
}
