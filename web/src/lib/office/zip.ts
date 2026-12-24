import { ApiError } from '../../api/client';

/** Unpacked, a small file can be huge. More than this is not a document. */
const MOST_BYTES = 200_000_000;

const FILE = 0x04034b50;
const ENTRY = 0x02014b50;
const END = 0x06054b50;
/** Older files of Office, and newer ones with a password, are no archives. */
const OLD_OFFICE = 0xd0cf11e0;

interface Entry {
  start: number;
  packed: number;
  size: number;
  method: number;
  /** Tells whether two versions of a part are the same, without unpacking. */
  sum: number;
}

/** An Office file: an archive with one part for each page, picture and so on. */
export class Archive {
  private unpacked = 0;

  private constructor(
    private readonly bytes: Uint8Array,
    private readonly entries: Map<string, Entry>,
  ) {}

  static async open(blob: Blob): Promise<Archive> {
    const bytes = new Uint8Array(await blob.arrayBuffer());
    const view = new DataView(bytes.buffer);
    if (bytes.length > 4 && view.getUint32(0) === OLD_OFFICE) throw new ApiError('preview_locked');
    // The list of parts is at the end, followed by a comment of any length.
    let end = bytes.length - 22;
    while (end >= 0 && view.getUint32(end, true) !== END) end--;
    if (end < 0) throw new ApiError('preview_failed', 'no archive');
    const names = new TextDecoder();
    const entries = new Map<string, Entry>();
    let at = view.getUint32(end + 16, true);
    for (let count = view.getUint16(end + 10, true); count > 0; count--) {
      if (at + 46 > bytes.length || view.getUint32(at, true) !== ENTRY) throw new ApiError('preview_failed', 'damaged');
      const nameLength = view.getUint16(at + 28, true);
      entries.set(names.decode(bytes.subarray(at + 46, at + 46 + nameLength)), {
        method: view.getUint16(at + 10, true),
        sum: view.getUint32(at + 16, true),
        packed: view.getUint32(at + 20, true),
        size: view.getUint32(at + 24, true),
        start: view.getUint32(at + 42, true),
      });
      at += 46 + nameLength + view.getUint16(at + 30, true) + view.getUint16(at + 32, true);
    }
    return new Archive(bytes, entries);
  }

  names(): string[] {
    return [...this.entries.keys()];
  }

  sum(name: string): number | undefined {
    return this.entries.get(name)?.sum;
  }

  async read(name: string): Promise<Uint8Array<ArrayBuffer> | null> {
    const entry = this.entries.get(name);
    if (!entry) return null;
    const view = new DataView(this.bytes.buffer);
    const { start } = entry;
    if (start + 30 > this.bytes.length || view.getUint32(start, true) !== FILE) throw new ApiError('preview_failed', name);
    const data = start + 30 + view.getUint16(start + 26, true) + view.getUint16(start + 28, true);
    const packed = this.bytes.slice(data, data + entry.packed);
    if (entry.method === 0) return packed;
    if (entry.method !== 8) throw new ApiError('preview_failed', name);
    return this.inflate(packed);
  }

  /** What the archive says about sizes may be wrong, so it is counted here. */
  private async inflate(packed: Uint8Array<ArrayBuffer>): Promise<Uint8Array<ArrayBuffer>> {
    const reader = new Blob([packed]).stream().pipeThrough(new DecompressionStream('deflate-raw')).getReader();
    const parts: Uint8Array[] = [];
    let size = 0;
    for (;;) {
      const { done, value } = await reader.read().catch((error) => {
        throw new ApiError('preview_failed', String(error));
      });
      if (done) break;
      parts.push(value);
      size += value.length;
      this.unpacked += value.length;
      if (this.unpacked > MOST_BYTES) {
        await reader.cancel();
        throw new ApiError('too_large');
      }
    }
    const whole = new Uint8Array(size);
    let at = 0;
    for (const part of parts) {
      whole.set(part, at);
      at += part.length;
    }
    return whole;
  }
}
