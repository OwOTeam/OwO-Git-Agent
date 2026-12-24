import type { Token, Tokens } from 'marked';
import type { WikiPage } from '../api/types';
import { readTokens } from './markdown';

/** A line of the contents: a page, a group of lines, or both. */
export interface Entry {
  title: string;
  /** Where it leads, as it was written. Null for a name that only stands above others. */
  address: string | null;
  /** The page itself, where it is known without looking. */
  page?: string;
  children: Entry[];
}

interface Link {
  title: string;
  address: string;
}

const inside = (token: Token): Token[] => ('tokens' in token && token.tokens) || [];

function words(tokens: Token[]): string {
  const read = (token: Token): string => {
    if (token.type === 'wikiLink') return (token as unknown as { words: string }).words;
    if (token.type === 'html') return '';
    if (token.type === 'br') return ' ';
    return inside(token).length ? words(inside(token)) : 'text' in token ? String(token.text) : '';
  };
  return tokens.map(read).join('').replaceAll(/\s+/g, ' ').trim();
}

function links(tokens: Token[]): Link[] {
  return tokens.flatMap((token): Link[] => {
    if (token.type === 'link') {
      const { href } = token as Tokens.Link;
      return [{ title: words([token]) || href, address: href }];
    }
    if (token.type === 'wikiLink') {
      const { words: title, target } = token as unknown as { words: string; target: string };
      return [{ title, address: target }];
    }
    const rows = token.type === 'table' ? [...(token as Tokens.Table).header, ...(token as Tokens.Table).rows.flat()] : [];
    const items = token.type === 'list' ? (token as Tokens.List).items : [];
    return links([...inside(token), ...items, ...rows.flatMap((cell) => cell.tokens)]);
  });
}

/** One line for each link, or one that only says something. */
function lines(tokens: Token[]): Entry[] {
  const found = links(tokens);
  if (found.length) return found.map((link) => ({ ...link, children: [] }));
  const title = words(tokens);
  return title ? [{ title, address: null, children: [] }] : [];
}

function listed(list: Tokens.List): Entry[] {
  return list.items.flatMap((item) => {
    const own = lines(item.tokens.filter((token) => token.type !== 'list'));
    const below = item.tokens.filter((token) => token.type === 'list').flatMap((token) => listed(token as Tokens.List));
    if (!own.length) return below;
    own.at(-1)!.children.push(...below);
    return own;
  });
}

/** `**Getting started**` on a line of its own is how most authors write a heading here. */
const isBold = (token: Token) => {
  const parts = inside(token).filter((part) => part.type !== 'br' && part.type !== 'html' && part.raw.trim());
  return token.type === 'paragraph' && parts.length === 1 && parts[0]!.type === 'strong';
};
const BOLD = 7;

/**
 * Reads the contents that the authors of a wiki wrote as Markdown. Headings and
 * bold lines become groups, lists become what is in them. Null if it leads
 * nowhere, so that something better can be shown.
 */
export function readContents(text: string): Entry[] | null {
  const top: Entry[] = [];
  const groups: { level: number; entry: Entry }[] = [];
  const add = (entries: Entry[]) => (groups.at(-1)?.entry.children ?? top).push(...entries);
  for (const token of readTokens(text)) {
    const level = token.type === 'heading' ? (token as Tokens.Heading).depth : isBold(token) ? BOLD : null;
    if (level !== null) {
      while (groups.length && groups.at(-1)!.level >= level) groups.pop();
      const [link] = links([token]);
      const entry = { title: link?.title ?? words([token]), address: link?.address ?? null, children: [] };
      if (!entry.title) continue;
      add([entry]);
      groups.push({ level, entry });
    } else if (token.type === 'list') add(listed(token as Tokens.List));
    else if (!['space', 'hr', 'def', 'html', 'code'].includes(token.type)) add(lines([token]));
  }
  const leads = (entry: Entry): boolean => entry.address !== null || entry.children.some(leads);
  return top.some(leads) ? top : null;
}

/** Without contents by hand, the folders are the groups. The first page stays first. */
export function contentsOf(pages: WikiPage[]): Entry[] {
  const top: Entry[] = [];
  const folder = (path: string[]): Entry[] =>
    path.reduce((level, title) => {
      const known = level.find((entry) => !entry.page && entry.title === title);
      if (known) return known.children;
      const entry: Entry = { title, address: null, children: [] };
      level.push(entry);
      return entry.children;
    }, top);
  const home = (page: WikiPage) => Number(page.kind !== 'home');
  for (const page of [...pages].sort((a, b) => home(a) - home(b))) {
    folder(page.path.split('/').slice(0, -1)).push({ title: page.title, address: null, page: page.path, children: [] });
  }
  return top;
}
