/** Most matches highlighted and counted at once, so long diffs stay responsive. */
export const MOST_HITS = 2000;

export interface TextRange {
  from: number;
  to: number;
}

export interface BlockHit extends TextRange {
  block: number;
}

export interface SearchResult<Hit> {
  hits: Hit[];
  /** True when there was at least one more match beyond the limit. */
  more: boolean;
}

export interface TextLike {
  data: string;
}

export interface TextPiece<N extends TextLike = Text> {
  node: N;
  /** Start offset inside `node.data`. */
  nodeOffset: number;
  /** Start offset inside the joined block text. */
  start: number;
  /** End offset inside the joined block text. */
  end: number;
}

export interface TextSpan<N extends TextLike = Text> {
  startNode: N;
  startOffset: number;
  endNode: N;
  endOffset: number;
}

export interface CollectedBlock {
  text: string;
  /** Lazily cached lowercase copy for pure-ASCII case-insensitive scans. */
  lower?: string;
  pieces: TextPiece[];
}

const NON_ASCII = /[^\x00-\x7f]/;

/**
 * Splits a text node's content into separate line chunks so lines inside `<pre>`
 * or logs never join across a line break. Preserves exact UTF-16 offsets.
 */
export function splitLines(text: string): { text: string; nodeOffset: number }[] {
  if (!text.includes('\n') && !text.includes('\r')) return [{ text, nodeOffset: 0 }];
  const lines: { text: string; nodeOffset: number }[] = [];
  let start = 0;
  for (let i = 0; i < text.length; i++) {
    const code = text.charCodeAt(i);
    if (code !== 10 && code !== 13) continue;
    lines.push({ text: text.slice(start, i), nodeOffset: start });
    if (code === 13 && text.charCodeAt(i + 1) === 10) i++;
    start = i + 1;
  }
  lines.push({ text: text.slice(start), nodeOffset: start });
  return lines;
}

/**
 * Lowercases code point by code point and maps every UTF-16 unit of the folded
 * string back to its original UTF-16 `[start, end)` range. Keeps offsets exact
 * for characters whose case changes length (e.g. Turkish `İ` -> `i\u0307`) and
 * surrogate pairs (emoji).
 */
function foldWithMap(text: string): { folded: string; starts: number[]; ends: number[] } {
  let folded = '';
  const starts: number[] = [];
  const ends: number[] = [];
  let offset = 0;
  for (const ch of text) {
    const next = offset + ch.length;
    const low = ch.toLowerCase();
    folded += low;
    for (let i = 0; i < low.length; i++) {
      starts.push(offset);
      ends.push(next);
    }
    offset = next;
  }
  return { folded, starts, ends };
}

/**
 * Finds literal non-overlapping occurrences of `query` in `text`.
 * Regular expression symbols are matched verbatim.
 */
export function findInText(
  text: string,
  query: string,
  caseSensitive = false,
  limit = MOST_HITS,
  asciiLower?: string,
): SearchResult<TextRange> {
  if (!query || !text || limit <= 0) return { hits: [], more: false };
  const hits: TextRange[] = [];

  if (caseSensitive) {
    let at = 0;
    while ((at = text.indexOf(query, at)) !== -1) {
      if (hits.length >= limit) return { hits, more: true };
      hits.push({ from: at, to: at + query.length });
      at += query.length;
    }
    return { hits, more: false };
  }

  if (!NON_ASCII.test(text) && !NON_ASCII.test(query)) {
    const hay = asciiLower ?? text.toLowerCase();
    const needle = query.toLowerCase();
    let at = 0;
    while ((at = hay.indexOf(needle, at)) !== -1) {
      if (hits.length >= limit) return { hits, more: true };
      hits.push({ from: at, to: at + needle.length });
      at += needle.length;
    }
    return { hits, more: false };
  }

  // In the same way as the text: as a whole word, a Greek Σ at the end becomes ς.
  const needle = foldWithMap(query).folded;
  const { folded, starts, ends } = foldWithMap(text);
  let at = 0;
  let lastTo = 0;
  while ((at = folded.indexOf(needle, at)) !== -1) {
    const from = starts[at]!;
    const to = ends[at + needle.length - 1]!;
    // Avoid emitting duplicate spans if a short query lands inside one expanded character.
    if (from >= lastTo) {
      if (hits.length >= limit) return { hits, more: true };
      hits.push({ from, to });
      lastTo = to;
    }
    at += needle.length;
  }
  return { hits, more: false };
}

/** Searches across independent blocks without joining text between blocks. */
export function findInBlocks(
  blocks: readonly (string | { text: string; lower?: string })[],
  query: string,
  caseSensitive = false,
  limit = MOST_HITS,
): SearchResult<BlockHit> {
  if (!query || limit <= 0) return { hits: [], more: false };
  const hits: BlockHit[] = [];
  for (let i = 0; i < blocks.length; i++) {
    const entry = blocks[i]!;
    const text = typeof entry === 'string' ? entry : entry.text;
    const lower = typeof entry === 'string' ? undefined : entry.lower;
    const left = limit - hits.length;
    if (left === 0) {
      if (findInText(text, query, caseSensitive, 1, lower).hits.length > 0) return { hits, more: true };
      continue;
    }
    const found = findInText(text, query, caseSensitive, left, lower);
    for (const hit of found.hits) hits.push({ block: i, from: hit.from, to: hit.to });
    if (found.more) return { hits, more: true };
  }
  return { hits, more: false };
}

/** Maps `[from, to)` in a joined block back to its start/end text nodes and offsets. */
export function locateSpan<N extends TextLike>(
  pieces: readonly TextPiece<N>[],
  from: number,
  to: number,
): TextSpan<N> | null {
  if (!pieces.length || from >= to) return null;
  let lo = 0;
  let hi = pieces.length - 1;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (pieces[mid]!.end <= from) lo = mid + 1;
    else hi = mid;
  }
  const first = pieces[lo];
  if (!first || first.start > from || first.end <= from) return null;

  const lastOffset = to - 1;
  let endIndex = lo;
  while (endIndex < pieces.length && pieces[endIndex]!.end <= lastOffset) endIndex++;
  const last = pieces[endIndex];
  if (!last || last.start > lastOffset || last.end <= lastOffset) return null;

  return {
    startNode: first.node,
    startOffset: first.nodeOffset + (from - first.start),
    endNode: last.node,
    endOffset: last.nodeOffset + (to - last.start),
  };
}

const SKIP_TAGS = new Set([
  'SCRIPT',
  'STYLE',
  'NOSCRIPT',
  'TEMPLATE',
  'BUTTON',
  'SVG',
  'INPUT',
  'TEXTAREA',
  'SELECT',
  'OPTION',
]);

const SKIP_SELECTOR =
  '[hidden], [aria-hidden="true"], [inert], [data-find-ignore], .find-bar, .line__no, .line__sign, .origins-table__numbers, .diff td.n, .diff .sign, .editor__numbers';

const BLOCK_TAGS = new Set([
  'ADDRESS',
  'ARTICLE',
  'ASIDE',
  'BLOCKQUOTE',
  'DD',
  'DETAILS',
  'DIALOG',
  'DIV',
  'DL',
  'DT',
  'FIELDSET',
  'FIGCAPTION',
  'FIGURE',
  'FOOTER',
  'FORM',
  'H1',
  'H2',
  'H3',
  'H4',
  'H5',
  'H6',
  'HEADER',
  'HGROUP',
  'HR',
  'LI',
  'MAIN',
  'NAV',
  'OL',
  'P',
  'PRE',
  'SECTION',
  'SUMMARY',
  'TABLE',
  'TBODY',
  'TD',
  'TFOOT',
  'TH',
  'THEAD',
  'TR',
  'UL',
  'BR',
]);

/** Avoids resolving computed styles on thousands of syntax-highlight tokens. */
function isHiddenElement(element: Element): boolean {
  if (SKIP_TAGS.has(element.tagName.toUpperCase())) return true;
  if (element.hasAttribute('hidden') || element.hasAttribute('inert')) return true;
  if (element.getAttribute('aria-hidden') === 'true') return true;
  if (element.matches(SKIP_SELECTOR)) return true;
  if (element.tagName === 'SPAN' && typeof element.className === 'string' && element.className.startsWith('code-')) {
    return false;
  }
  const checker = element as { checkVisibility?: (options?: { visibilityProperty?: boolean }) => boolean };
  if (typeof checker.checkVisibility === 'function') {
    return !checker.checkVisibility({ visibilityProperty: true });
  }
  const style = getComputedStyle(element);
  return style.display === 'none' || style.visibility === 'hidden' || style.visibility === 'collapse';
}

/**
 * Walks `root` and returns independent searchable text blocks. Inline spans
 * inside a line, paragraph, or cell join together; different blocks and lines
 * never join.
 */
export function collectBlocks(root: HTMLElement): CollectedBlock[] {
  const blocks: CollectedBlock[] = [];
  let text = '';
  let pieces: TextPiece[] = [];

  const flush = () => {
    if (pieces.length) {
      blocks.push({ text, pieces });
      text = '';
      pieces = [];
    }
  };

  const appendText = (node: Text) => {
    const raw = node.data;
    if (!raw) return;
    const chunks = splitLines(raw);
    for (let i = 0; i < chunks.length; i++) {
      if (i > 0) flush();
      const chunk = chunks[i]!;
      if (!chunk.text) continue;
      const start = text.length;
      text += chunk.text;
      pieces.push({ node, nodeOffset: chunk.nodeOffset, start, end: text.length });
    }
  };

  const walk = (node: Node) => {
    if (node.nodeType === Node.TEXT_NODE) {
      appendText(node as Text);
      return;
    }
    if (node.nodeType !== Node.ELEMENT_NODE) return;
    const element = node as Element;
    if (isHiddenElement(element)) return;

    const tag = element.tagName.toUpperCase();
    const isBlock = BLOCK_TAGS.has(tag);
    if (isBlock) flush();

    // Closed `<details>` only exposes its direct `<summary>` child.
    if (tag === 'DETAILS' && !(element as HTMLDetailsElement).open) {
      for (const child of element.children) {
        if (child.tagName.toUpperCase() === 'SUMMARY') walk(child);
      }
      flush();
      return;
    }
    // Folding `<details>` is closing and its content is about to disappear.
    if (tag === 'DETAILS' && element.hasAttribute('data-folding')) {
      for (const child of element.children) {
        if (child.tagName.toUpperCase() === 'SUMMARY') walk(child);
      }
      flush();
      return;
    }

    for (let child = element.firstChild; child; child = child.nextSibling) {
      walk(child);
    }
    if (isBlock) flush();
  };

  walk(root);
  flush();
  return blocks;
}

/** Builds a DOM Range for a match span inside a collected block. */
export function rangeOfHit(block: CollectedBlock, hit: TextRange): Range | null {
  const span = locateSpan(block.pieces, hit.from, hit.to);
  if (!span) return null;
  try {
    const range = document.createRange();
    range.setStart(span.startNode, span.startOffset);
    range.setEnd(span.endNode, span.endOffset);
    return range;
  } catch {
    return null;
  }
}

/** Returns the cached ASCII lowercase copy for fast repeated scans. */
export function lowerOf(block: CollectedBlock): string | undefined {
  if (block.lower !== undefined) return block.lower;
  if (!NON_ASCII.test(block.text)) block.lower = block.text.toLowerCase();
  return block.lower;
}
