import DOMPurify from 'dompurify';
import { Marked, type Renderer, type Token, type TokenizerAndRendererExtension, type Tokens } from 'marked';
import type { Block } from './blocks';
import { formulas } from './formulas';

const escape = (text: string) => text.replace(/[&<>"]/g, (sign) => `&#${sign.charCodeAt(0)};`);

const renderer = {
  // A box that cannot be ticked is a sign, not a control.
  checkbox: ({ checked }: Tokens.Checkbox) => (checked ? '☑ ' : '☐ '),
  listitem(this: Renderer, item: Tokens.ListItem): string | false {
    if (!item.task) return false;
    return `<li data-task>${this.parser.parse(item.tokens)}</li>\n`;
  },
  // Its language is only ever looked up by name, never used as a style.
  code: ({ text, lang }: Tokens.Code) =>
    `<pre><code data-lang="${escape(lang?.trim().split(/\s/)[0] ?? '')}">${escape(text)}\n</code></pre>\n`,
};

/** `[[Page]]` or `[[Words|Page]]`, as in a wiki. */
const wikiLink: TokenizerAndRendererExtension = {
  name: 'wikiLink',
  level: 'inline',
  start: (text) => text.indexOf('[['),
  tokenizer(text) {
    const found = /^\[\[([^\]|\n]+)(?:\|([^\]\n]+))?\]\]/.exec(text);
    if (!found) return undefined;
    const [raw, first, second] = found;
    return { type: 'wikiLink', raw, words: first!.trim(), target: (second ?? first)!.trim() };
  },
  renderer: ({ words, target }) => {
    const [text, address] = [words, target].map(escape);
    const picture = /\.(png|jpe?g|gif|webp|svg)$/i.test(words);
    return picture ? `<img src="${text}" alt="">` : `<a href="${address}">${text}</a>`;
  },
};

const reader = (...extensions: TokenizerAndRendererExtension[]) => new Marked({ gfm: true, renderer, extensions });
const plain = { file: reader(), wiki: reader(wikiLink) };
const withFormulas = { file: reader(...formulas), wiki: reader(wikiLink, ...formulas) };

const FRONT_MATTER = /^---\r?\n([\s\S]*?)\r?\n---[ \t]*(?:\r?\n|$)/;

/** The parts of a page of a wiki, for whoever needs its structure and not its looks. */
export const readTokens = (text: string): Token[] => plain.wiki.lexer(text.replace(FRONT_MATTER, ''));

/** `figures`: formulas are kept apart, for whoever draws them. Otherwise `$` is a sign like any other. */
export function readBlocks(text: string, kind: 'file' | 'wiki' = 'file', figures = false): Block[] {
  const parser = (figures && text.includes('$') ? withFormulas : plain)[kind];
  const front = text.match(FRONT_MATTER);
  const blocks: Block[] = [];
  const add = (token: Token) => blocks.push({ key: token.raw.trim(), html: parser.parser([token]) });
  if (front) add({ type: 'code', raw: front[0], text: front[1]!, lang: 'yaml' } as Tokens.Code);
  for (const token of parser.lexer(front ? text.slice(front[0].length) : text)) {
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

/** Where a link inside the project leads. */
export interface PageLink {
  /** Null if there is no such page yet. */
  page: string | null;
  /** What was asked for, to offer creating it. */
  name: string;
  /** A heading on the page. */
  anchor: string;
  /** A file of the project that is no page, by its path in the project. */
  file?: string;
  /** The project has no such file. */
  gone?: boolean;
}

interface Options {
  external: (alt: string) => string;
  /** Pictures from the internet are wanted. Whoever shows the text gets them. */
  online?: boolean;
  /** Finds pages. Without it, or if it returns null, a link leads nowhere. */
  link?: (address: string) => PageLink | null;
  /** What to say about a link to a file that is not there: next to it, and in full. */
  gone?: (file: string) => { note: string; full: string };
  /** The full address of what lies next to the text, if it can be seen somewhere else. */
  outside?: (address: string) => string | null;
}

/**
 * Harmless elements for a block. The text comes from a repository, which may
 * be anybody's: no scripts, no styles, no forms, no names that this interface
 * uses itself, and nothing is fetched from the internet by the page.
 */
export function buildBlock(html: string, { external, online, link: find, gone, outside }: Options): DocumentFragment {
  const part = DOMPurify.sanitize(html, {
    RETURN_DOM_FRAGMENT: true,
    USE_PROFILES: { html: true },
    FORBID_TAGS: ['style', 'form', 'input', 'button', 'select', 'textarea', 'dialog', 'audio', 'video', 'source', 'picture'],
    FORBID_ATTR: ['style', 'class', 'id', 'name', 'srcset', 'background', 'tabindex', 'role'],
    ALLOW_DATA_ATTR: false,
    ADD_ATTR: ['data-lang', 'data-formula', 'data-task'],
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
    const written = link.getAttribute('href') ?? '';
    const whole = /^[a-z][a-z\d+.-]*:|^\/\//i.test(written) || !written;
    const target = find?.(written);
    const address = (!whole && !target && outside?.(written)) || written;
    if (target?.gone) {
      const { note = '', full = target.file } = gone?.(target.file!) ?? {};
      link.removeAttribute('href');
      link.title = full!;
      link.dataset.gone = '';
      const words = document.createElement('span');
      words.dataset.gone = '';
      words.textContent = note;
      link.after(' ', words);
    } else if (target) {
      // Followed by the interface, which knows how to show the page.
      link.href = '#';
      link.dataset.name = target.name;
      link.dataset.anchor = target.anchor;
      if (target.file !== undefined) {
        link.dataset.opens = target.file;
        link.title = target.file;
      } else if (target.page === null) link.dataset.missing = '';
      else link.dataset.page = target.page;
    } else if (/^(https?:|mailto:)/i.test(address)) {
      link.href = address;
      link.target = '_blank';
      link.rel = 'noreferrer noopener';
    } else {
      // There is no page behind it here.
      link.removeAttribute('href');
      link.title = address;
      if (!whole) link.dataset.relative = '';
    }
  }
  for (const image of part.querySelectorAll('img')) {
    const address = image.getAttribute('src') ?? '';
    // Without words of the author, the name of the file has to do.
    if (!image.hasAttribute('alt')) image.alt = address.startsWith('data:') ? '' : address.slice(address.lastIndexOf('/') + 1);
    if (address.startsWith('data:image/')) continue;
    image.removeAttribute('src');
    if (online && /^(https?:)?\/\//i.test(address)) {
      image.dataset.online = address.startsWith('//') ? `https:${address}` : address;
    } else if (/^([a-z][a-z\d+.-]*:|\/\/)/i.test(address)) {
      const note = document.createElement('span');
      note.dataset.external = '';
      note.title = address;
      note.textContent = external(image.alt);
      image.replaceWith(note);
    } else {
      image.dataset.file = address;
      // Without words of its own, the name says more than nothing.
      if (!image.alt) image.alt = address.split('/').at(-1)!;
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
