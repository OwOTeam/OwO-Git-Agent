import type { Page } from '@playwright/test';
import { deflateRawSync, deflateSync } from 'node:zlib';

/** Small files of many kinds, made here so that nothing binary is stored. */

/** A picture with a square of another colour in it. */
export function png(width: number, height: number, square: [number, number, number]): Buffer {
  const rows = Buffer.alloc((width * 4 + 1) * height);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const inside = x > width / 4 && x < width / 2 && y > height / 4 && y < height / 2;
      const [r, g, b] = inside ? square : [90, 140, 220];
      rows.set([r!, g!, b!, x > width * 0.8 ? 0 : 255], y * (width * 4 + 1) + 1 + x * 4);
    }
  }
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width, 0);
  head.writeUInt32BE(height, 4);
  head.set([8, 6, 0, 0, 0], 8);
  const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  return Buffer.concat([signature, chunk('IHDR', head), chunk('IDAT', deflateSync(rows)), chunk('IEND', Buffer.alloc(0))]);
}

function chunk(name: string, data: Buffer): Buffer {
  const body = Buffer.concat([Buffer.from(name, 'latin1'), data]);
  const [length, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
  length.writeUInt32BE(data.length);
  sum.writeUInt32BE(crc(body));
  return Buffer.concat([length, body, sum]);
}

export function crc(data: Buffer): number {
  let value = 0xffffffff;
  for (const byte of data) {
    value ^= byte;
    for (let bit = 0; bit < 8; bit++) value = value & 1 ? (value >>> 1) ^ 0xedb88320 : value >>> 1;
  }
  return (value ^ 0xffffffff) >>> 0;
}

/** The same picture as draw.io exports it, with the diagram inside. */
export function pngWithDiagram(xml: string): Buffer {
  const picture = png(40, 40, [255, 255, 255]);
  const text = Buffer.from(`mxfile\0${encodeURIComponent(xml)}`, 'latin1');
  // After the signature and the head.
  return Buffer.concat([picture.subarray(0, 33), chunk('tEXt', text), picture.subarray(33)]);
}

/** Recorded by the browser, because it can and no other program is needed. */
export async function film(page: Page, pictures: number): Promise<Buffer> {
  const bytes = await page.evaluate(async (count) => {
    const canvas = document.createElement('canvas');
    [canvas.width, canvas.height] = [64, 48];
    const recorder = new MediaRecorder(canvas.captureStream(20), { mimeType: 'video/webm' });
    const parts: Blob[] = [];
    recorder.ondataavailable = (event) => parts.push(event.data);
    recorder.start();
    for (let at = 0; at < count; at++) {
      canvas.getContext('2d')!.fillRect((at * 8) % 64, 0, 8, 48);
      await new Promise((resolve) => setTimeout(resolve, 60));
    }
    await new Promise((resolve) => {
      recorder.onstop = resolve;
      recorder.stop();
    });
    return [...new Uint8Array(await new Blob(parts).arrayBuffer())];
  }, pictures);
  return Buffer.from(bytes);
}

/** One second of a tone. */
export function wav(pitch: number): Buffer {
  const rate = 8000;
  const head = Buffer.alloc(44);
  head.write('RIFF', 0);
  head.writeUInt32LE(36 + rate, 4);
  head.write('WAVEfmt ', 8);
  head.writeUInt32LE(16, 16);
  head.writeUInt16LE(1, 20);
  head.writeUInt16LE(1, 22);
  head.writeUInt32LE(rate, 24);
  head.writeUInt32LE(rate, 28);
  head.writeUInt16LE(1, 32);
  head.writeUInt16LE(8, 34);
  head.write('data', 36);
  head.writeUInt32LE(rate, 40);
  const tone = Array.from({ length: rate }, (_, at) => 128 + Math.round(60 * Math.sin((at * pitch * 2 * Math.PI) / rate)));
  return Buffer.concat([head, Buffer.from(tone)]);
}

/** A document with one line of text on each page. */
export function pdf(pages: string[]): Buffer {
  const objects = [
    '<< /Type /Catalog /Pages 2 0 R >>',
    `<< /Type /Pages /Count ${pages.length} /Kids [${pages.map((_, at) => `${4 + at * 2} 0 R`).join(' ')}] >>`,
    '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>',
    ...pages.flatMap((text, at) => {
      const content = `BT /F1 24 Tf 40 120 Td (${text}) Tj ET`;
      return [
        `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 360 200] /Contents ${5 + at * 2} 0 R /Resources << /Font << /F1 3 0 R >> >> >>`,
        `<< /Length ${content.length} >>\nstream\n${content}\nendstream`,
      ];
    }),
  ];
  let text = '%PDF-1.4\n';
  const places = objects.map((object, at) => {
    const place = text.length;
    text += `${at + 1} 0 obj\n${object}\nendobj\n`;
    return place;
  });
  const table = text.length;
  text += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  text += places.map((place) => `${String(place).padStart(10, '0')} 00000 n \n`).join('');
  text += `trailer << /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${table}\n%%EOF\n`;
  return Buffer.from(text, 'latin1');
}

const shape = (id: string, label: string, x: number, y: number, style = '') =>
  `<mxCell id="${id}" value="${label}" style="rounded=1;whiteSpace=wrap;html=1;${style}" vertex="1" parent="1">` +
  `<mxGeometry x="${x}" y="${y}" width="120" height="60" as="geometry"/></mxCell>`;
const arrow = (id: string, from: string, to: string) =>
  `<mxCell id="${id}" style="edgeStyle=orthogonalEdgeStyle;html=1;" edge="1" parent="1" source="${from}" target="${to}">` +
  `<mxGeometry relative="1" as="geometry"/></mxCell>`;
const model = (cells: string, view = '') =>
  `<mxGraphModel ${view}><root><mxCell id="0"/><mxCell id="1" parent="0"/>${cells}</root></mxGraphModel>`;

const OLD =
  shape('a', 'Order', 0, 0) +
  shape('b', 'Pay &lt;img src=x onerror=&quot;window.broken=1&quot;&gt;', 0, 120, 'fillColor=#dae8fc;strokeColor=#6c8ebf;') +
  shape('c', 'Call the customer', 200, 120) +
  arrow('ab', 'a', 'b') +
  arrow('ac', 'a', 'c');
const NEW =
  shape('a', 'Order', 0, 0) +
  shape('b', 'Pay online', 0, 120, 'fillColor=#dae8fc;strokeColor=#6c8ebf;') +
  shape('d', 'Send', 0, 240) +
  arrow('ab', 'a', 'b') +
  arrow('bd', 'b', 'd');

export const diagram = {
  before: `<mxfile><diagram id="p" name="Shop">${model(OLD)}</diagram></mxfile>`,
  after: `<mxfile><diagram id="p" name="Shop">${model(NEW, 'dx="99" dy="42"')}</diagram></mxfile>`,
  /** The same as `before`, written in the older, compressed way. */
  packed: `<mxfile><diagram id="p" name="Shop">${deflateRawSync(encodeURIComponent(model(OLD))).toString('base64')}</diagram></mxfile>`,
};
