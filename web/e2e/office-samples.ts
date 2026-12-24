import { deflateRawSync } from 'node:zlib';
import { crc, png } from './samples';

/** An archive as Office writes it: some parts packed, some not. */
function zip(parts: Record<string, string | Buffer>): Buffer {
  const files: Buffer[] = [];
  const list: Buffer[] = [];
  let place = 0;
  for (const [name, content] of Object.entries(parts)) {
    const data = Buffer.from(content);
    const packed = typeof content === 'string' ? deflateRawSync(data) : data;
    const shared = Buffer.alloc(26);
    shared.writeUInt16LE(20, 0);
    shared.writeUInt16LE(typeof content === 'string' ? 8 : 0, 4);
    shared.writeUInt32LE(crc(data), 10);
    shared.writeUInt32LE(packed.length, 14);
    shared.writeUInt32LE(data.length, 18);
    shared.writeUInt16LE(Buffer.byteLength(name), 22);
    const start = Buffer.alloc(4);
    start.writeUInt32LE(place);
    files.push(Buffer.from('PK\x03\x04'), shared, Buffer.from(name), packed);
    list.push(Buffer.from('PK\x01\x02\x14\x00', 'latin1'), shared, Buffer.alloc(10), start, Buffer.from(name));
    place += 30 + Buffer.byteLength(name) + packed.length;
  }
  const names = Buffer.concat(list);
  const end = Buffer.alloc(22);
  end.write('PK\x05\x06', 'latin1');
  end.writeUInt16LE(Object.keys(parts).length, 8);
  end.writeUInt16LE(Object.keys(parts).length, 10);
  end.writeUInt32LE(names.length, 12);
  end.writeUInt32LE(place, 16);
  return Buffer.concat([...files, names, end]);
}

const TYPE = 'http://schemas.openxmlformats.org/officeDocument/2006/relationships';
const relations = (items: Record<string, [type: string, target: string]>) =>
  `<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${Object.entries(items)
    .map(([id, [type, target]]) => `<Relationship Id="${id}" Type="${TYPE}/${type}" Target="${target}"/>`)
    .join('')}</Relationships>`;
const R = `xmlns:r="${TYPE}"`;

const W = `xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" ${R}`;
const paragraph = (text: string, look = '') => `<w:p><w:pPr>${look}</w:pPr><w:r><w:t xml:space="preserve">${text}</w:t></w:r></w:p>`;
const picture = `<w:p><w:r><w:drawing><a:blip xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" r:embed="p1"/></w:drawing></w:r></w:p>`;
const step = (text: string) => paragraph(text, '<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>');

interface WordSample {
  port: string;
  steps: string[];
  /** In a table, next to a number that stays. */
  count: string;
  colour?: string;
  extra?: string;
}

export function word({ port, steps, count, colour = '000000', extra = '' }: WordSample): Buffer {
  const cell = (text: string) => `<w:tc>${paragraph(text)}</w:tc>`;
  return zip({
    '[Content_Types].xml': '<Types/>',
    '_rels/.rels': relations({ r1: ['officeDocument', 'word/document.xml'] }),
    'word/_rels/document.xml.rels': relations({
      s: ['styles', 'styles.xml'],
      n: ['numbering', 'numbering.xml'],
      f: ['footnotes', 'footnotes.xml'],
      p1: ['image', 'media/image1.png'],
    }),
    'word/styles.xml': `<w:styles ${W}><w:style w:type="paragraph" w:styleId="berschrift1"><w:name w:val="heading 1"/></w:style></w:styles>`,
    'word/numbering.xml':
      `<w:numbering ${W}><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>` +
      `<w:lvlText w:val="%1."/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>`,
    'word/footnotes.xml': `<w:footnotes ${W}><w:footnote w:id="2">${paragraph('Only on this computer.')}</w:footnote></w:footnotes>`,
    'word/media/image1.png': png(40, 20, [220, 40, 40]),
    'word/document.xml':
      `<w:document ${W}><w:body>${paragraph('Manual', '<w:pStyle w:val="berschrift1"/>')}` +
      // Word cuts sentences into pieces wherever somebody typed.
      `<w:p><w:r><w:rPr><w:color w:val="${colour}"/></w:rPr><w:t xml:space="preserve">The service listens </w:t></w:r>` +
      `<w:r><w:t xml:space="preserve">on port </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>${port}</w:t></w:r>` +
      `<w:r><w:t xml:space="preserve"> by default.</w:t></w:r><w:r><w:footnoteReference w:id="2"/></w:r></w:p>` +
      `${steps.map(step).join('')}<w:tbl><w:tr>${cell('Pears')}${cell(count)}${cell('12')}</w:tr></w:tbl>${picture}${extra}</w:body></w:document>`,
  });
}

/** Text that must not be taken for a part of the page. */
export const hostile = paragraph('&lt;img src=x onerror="window.broken=1"&gt;');

const P = `xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" ${R}`;

export interface SlideSample {
  id: number;
  title: string;
  points?: string[];
  note?: string;
  /** Distance from the left, to change only the look. */
  x?: number;
}

export function slides(list: SlideSample[]): Buffer {
  const text = (lines: string[]) => `<p:txBody>${lines.map((line) => `<a:p><a:r><a:t>${line}</a:t></a:r></a:p>`).join('')}</p:txBody>`;
  const box = (type: string, lines: string[], x = 0) =>
    `<p:sp><p:nvSpPr><p:nvPr><p:ph type="${type}"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="${x}" y="0"/></a:xfrm></p:spPr>${text(lines)}</p:sp>`;
  const parts: Record<string, string> = {
    '_rels/.rels': relations({ r1: ['officeDocument', 'ppt/presentation.xml'] }),
    'ppt/presentation.xml': `<p:presentation ${P}><p:sldIdLst>${list.map((item, at) => `<p:sldId id="${item.id}" r:id="s${at}"/>`).join('')}</p:sldIdLst></p:presentation>`,
    'ppt/_rels/presentation.xml.rels': relations(
      Object.fromEntries(list.map((_, at) => [`s${at}`, ['slide', `slides/slide${at + 1}.xml`]])),
    ),
  };
  list.forEach((item, at) => {
    parts[`ppt/slides/slide${at + 1}.xml`] =
      `<p:sld ${P}><p:cSld><p:spTree>${box('body', item.points ?? [], item.x)}${box('title', [item.title])}</p:spTree></p:cSld></p:sld>`;
    if (!item.note) return;
    parts[`ppt/slides/_rels/slide${at + 1}.xml.rels`] = relations({ n: ['notesSlide', `../notesSlides/notes${at + 1}.xml`] });
    parts[`ppt/notesSlides/notes${at + 1}.xml`] = `<p:notes ${P}><p:cSld><p:spTree>${box('body', [item.note])}</p:spTree></p:cSld></p:notes>`;
  });
  return zip(parts);
}

/** Cells as written in Excel: `=A1*2` is a formula, with its result after "|". */
export function workbook(sheets: Record<string, (string | number)[][]>): Buffer {
  const names = Object.keys(sheets);
  const parts: Record<string, string> = {
    '_rels/.rels': relations({ r1: ['officeDocument', 'xl/workbook.xml'] }),
    'xl/workbook.xml': `<workbook ${R}><sheets>${names.map((name, at) => `<sheet name="${name}" sheetId="${at + 1}" r:id="s${at}"/>`).join('')}</sheets></workbook>`,
    'xl/_rels/workbook.xml.rels': relations(
      Object.fromEntries(names.map((_, at) => [`s${at}`, ['worksheet', `worksheets/sheet${at + 1}.xml`]])),
    ),
  };
  names.forEach((name, index) => {
    const rows = sheets[name]!.map((row, at) => {
      const cells = row.map((value, column) => {
        const place = `r="${String.fromCharCode(65 + column)}${at + 1}"`;
        if (typeof value === 'number') return `<c ${place}><v>${value}</v></c>`;
        if (!value.startsWith('=')) return `<c ${place} t="inlineStr"><is><t>${value}</t></is></c>`;
        const [formula, result] = value.slice(1).split('|');
        return `<c ${place}><f>${formula}</f><v>${result}</v></c>`;
      });
      return `<row r="${at + 1}">${cells.join('')}</row>`;
    });
    parts[`xl/worksheets/sheet${index + 1}.xml`] = `<worksheet><sheetData>${rows.join('')}</sheetData></worksheet>`;
  });
  return zip(parts);
}
