import type { WikiPage } from '../api/types';
import { resolvePath, type PageLink } from './markdown';

/** GitHub treats spaces and hyphens, and upper and lower case, as the same. */
const plain = (name: string) => name.trim().toLowerCase().replaceAll(/\s+/g, '-');
const withoutEnding = (path: string) => path.replace(/\.(md|markdown|mdown|mkdn|html?)$/i, '');
const lastPart = (path: string) => path.slice(path.lastIndexOf('/') + 1);

function decode(text: string): string {
  try {
    return decodeURIComponent(text);
  } catch {
    return text;
  }
}

/** The address of a heading, made in the way of GitHub. */
export const slug = (heading: string) =>
  heading
    .trim()
    .toLowerCase()
    .replaceAll(/[^\p{L}\p{N}\p{M}\s_-]/gu, '')
    .replaceAll(/\s/g, '-');

/**
 * Finds the page a link leads to: by its path as in any folder of texts, or
 * by its name alone as in a wiki. Null for the web and for files that are no
 * pages.
 */
export function findPage(address: string, from: string, pages: WikiPage[], url: string | null): PageLink | null {
  let target = address;
  if (url && target.toLowerCase().startsWith(url.toLowerCase())) {
    const rest = target.slice(url.length);
    if (rest && !/^[/#]/.test(rest)) return null;
    target = rest.replace(/^\//, '') || 'Home';
  }
  if (/^([a-z][a-z\d+.-]*:|\/\/)/i.test(target)) return null;
  const cut = target.indexOf('#');
  const anchor = cut < 0 ? '' : decode(target.slice(cut + 1));
  const path = decode((cut < 0 ? target : target.slice(0, cut)).replace(/\?.*$/, ''));
  if (!path) return { page: from, name: '', anchor };

  const resolved = resolvePath(from, path);
  const exact = pages.find((page) => page.path === resolved);
  if (exact) return { page: exact.path, name: '', anchor };
  // `Set up` may be meant for `guide/Set-up.md`.
  const name = plain(lastPart(withoutEnding(path)));
  const known = pages.find((page) => plain(lastPart(withoutEnding(page.path))) === name);
  if (known) return { page: known.path, name: '', anchor };
  // Pictures, code and other files cannot be created as pages.
  const ending = /\.([a-z\d]{1,8})$/i.exec(path);
  if (ending && withoutEnding(path) === path && !/^\d+$/.test(ending[1]!)) return null;
  return { page: null, name: withoutEnding(resolved ?? path), anchor };
}
