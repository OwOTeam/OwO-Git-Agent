export interface Trailer {
  name: string;
  value: string;
}

/** `Signed-off-by: Ann <ann@example.com>`; a URL is not one. */
const TRAILER = /^([A-Z][A-Za-z]*(?:-[A-Za-z]+)*): (.+)$/;

/**
 * Separates the last paragraph if it consists of notes such as
 * `Co-authored-by`. They are about the commit and not part of the text.
 */
export function splitTrailers(body: string): { text: string; trailers: Trailer[] } {
  const paragraphs = body.trim().split(/\n\s*\n/);
  const last = paragraphs.at(-1) ?? '';
  const lines = last.split('\n').map((line) => line.trim());
  const trailers = lines.map((line) => TRAILER.exec(line));
  // A normal sentence can contain a colon, so at least one name has a hyphen.
  const sure = trailers.every(Boolean) && lines.some((line) => /^[A-Za-z]+-[A-Za-z-]+: /.test(line));
  if (!sure) return { text: body.trim(), trailers: [] };
  return {
    text: paragraphs.slice(0, -1).join('\n\n').trim(),
    trailers: trailers.map((found) => ({ name: found![1]!, value: found![2]! })),
  };
}

/** Lines that begin like this start something new. */
const STARTS = /^\s*(?:[-*+•>#|]|\d+[.)]\s|```)/;
/** Shorter lines were probably meant to end where they do. */
const FULL_LINE = 50;

/**
 * Messages are usually broken at 72 letters, which looks torn in any other
 * width. Lines of one sentence come together; lists and code stay as they are.
 */
export function reflow(text: string): string {
  const out: string[] = [];
  let code = false;
  let before = '';
  for (const line of text.split('\n')) {
    const fence = line.trimStart().startsWith('```');
    const indent = line.length - line.trimStart().length;
    // Below a list, a small indent goes on with its point. Elsewhere it is code.
    const goesOn = indent === 0 ? !/^\s/.test(before) : indent <= 4 && /^\s*(?:[-*+•]|\d+[.)])\s|^\s/.test(before);
    if (!code && !fence && before.length >= FULL_LINE && line.trim() && goesOn && !STARTS.test(line)) {
      out[out.length - 1] += ` ${line.trim()}`;
    } else {
      out.push(line);
    }
    if (fence) code = !code;
    before = line;
  }
  return out.join('\n');
}
