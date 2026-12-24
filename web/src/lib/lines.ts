/** Editors work with one kind of line end. The service keeps the original one. */
export const unify = (text: string) => text.replaceAll('\r\n', '\n');

/**
 * A whole file as the lines the service compares. `ended` says whether the
 * original ends with a line end, which then is not a line of its own.
 */
export function fileLines(text: string, ended: boolean): string[] {
  if (text === '') return [];
  const lines = text.split('\n');
  if (ended && lines.at(-1) === '') lines.pop();
  return lines;
}

/** Changes whenever the bytes do. Not for secrets, only to notice a change. */
export function stamp(bytes: ArrayBuffer): string {
  let hash = 0x811c9dc5;
  for (const byte of new Uint8Array(bytes)) hash = Math.imul(hash ^ byte, 0x01000193);
  return `${bytes.byteLength}:${hash >>> 0}`;
}

/** Null if the bytes are not text that can be saved again without a loss. */
export function readText(bytes: ArrayBuffer): string | null {
  // Text contains no zero bytes; nearly everything else does early on.
  if (new Uint8Array(bytes, 0, Math.min(bytes.byteLength, 8000)).includes(0)) return null;
  try {
    return new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(bytes);
  } catch {
    return null;
  }
}
