import DOMPurify from 'dompurify';
import { Marked, type Token, type Tokens } from 'marked';

/** A paragraph, heading, list item, table and so on. */
export interface Block {
  /** The source, by which two versions are compared. */
  key: string;
  html: string;
}

const marked = new Marked({
  gfm: true,
  renderer: {
    // A box that cannot be ticked is a sign, not a control.
    checkbox: ({ checked }) => (checked ? '☑ ' : '☐ '),
  },
});

const FRONT_MATTER = /^---\r?\n([\s\S]*?)\r?\n---[ \t]*(?:\r?\n|$)/;

export function readBlocks(text: string): Block[] {
  const front = text.match(FRONT_MATTER);
  const blocks: Block[] = [];
  const add = (token: Token) => blocks.push({ key: token.raw.trim(), html: marked.parser([token]) });
  if (front) add({ type: 'code', raw: front[0], text: front[1]!, lang: 'yaml' } as Tokens.Code);
  for (const token of marked.lexer(front ? text.slice(front[0].length) : text)) {
    if (token.type === 'space' || token.type === 'def') continue;
    if (token.type !== 'list') {
      add(token);
      continue;
    }
    // Item by item, so that one new point does not mark the whole list.
    const list = token as Tokens.List;
    list.items.forEach((item, at) => {
      const start = list.ordered ? Number(list.start || 1) + at : list.start;
      add({ ...list, raw: item.raw, items: [item], start } as Tokens.List);
    });
  }
  return blocks;
}

/**
 * Harmless elements for a block. The text comes from a repository, which may
 * be anybody's: no scripts, no styles, no forms, no names that this interface
 * uses itself, and nothing is fetched from the internet.
 */
export function buildBlock(html: string, words: { external: (alt: string) => string }): DocumentFragment {
  const part = DOMPurify.sanitize(html, {
    RETURN_DOM_FRAGMENT: true,
    USE_PROFILES: { html: true },
    FORBID_TAGS: ['style', 'form', 'input', 'button', 'select', 'textarea', 'dialog', 'audio', 'video', 'source', 'picture'],
    FORBID_ATTR: ['style', 'class', 'id', 'name', 'srcset', 'background', 'tabindex', 'role'],
    ALLOW_DATA_ATTR: false,
    ALLOW_ARIA_ATTR: false,
  });
  if (!part) return document.createDocumentFragment();
  for (const heading of part.querySelectorAll('h1, h2, h3, h4, h5, h6')) {
    // The page has its own headings above these.
    const level = Number(heading.tagName[1]);
    const lower = document.createElement(`h${Math.min(level + 2, 6)}`);
    lower.dataset.level = String(level);
    lower.append(...heading.childNodes);
    heading.replaceWith(lower);
  }
  for (const link of part.querySelectorAll('a')) {
    const address = link.getAttribute('href') ?? '';
    if (/^(https?:|mailto:)/i.test(address)) {
      link.target = '_blank';
      link.rel = 'noreferrer noopener';
    } else {
      // There is no page behind it here.
      link.removeAttribute('href');
      link.title = address;
    }
  }
  for (const image of part.querySelectorAll('img')) {
    const address = image.getAttribute('src') ?? '';
    if (address.startsWith('data:image/')) continue;
    image.removeAttribute('src');
    if (/^([a-z][a-z\d+.-]*:|\/\/)/i.test(address)) {
      const note = document.createElement('span');
      note.dataset.external = '';
      note.title = address;
      note.textContent = words.external(image.alt);
      image.replaceWith(note);
    } else {
      image.dataset.file = address;
    }
  }
  for (const table of part.querySelectorAll('table')) {
    const scroller = document.createElement('div');
    scroller.dataset.table = '';
    scroller.tabIndex = 0;
    table.replaceWith(scroller);
    scroller.append(table);
  }
  return part;
}

/** `../img/a.png` in `docs/guide.md` is `img/a.png`. Null outside the project. */
export function resolvePath(from: string, address: string): string | null {
  let clean = address.replace(/[?#].*$/, '');
  try {
    clean = decodeURIComponent(clean);
  } catch {
    // Not encoded: take it as it is.
  }
  const parts = clean.startsWith('/') ? [] : from.split('/').slice(0, -1);
  for (const part of clean.split('/')) {
    if (part === '' || part === '.') continue;
    if (part !== '..') parts.push(part);
    else if (parts.pop() === undefined) return null;
  }
  return parts.length ? parts.join('/') : null;
}
