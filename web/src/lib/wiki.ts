import type { WikiPage } from '../api/types';
import { resolvePath, type PageLink } from './markdown';
import { foldersOf } from './tree';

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

/** Brings a heading into view, if there is one with this address. */
export function showHeading(area: HTMLElement | null, anchor: string) {
  const headings = [...(area?.querySelectorAll<HTMLElement>('[data-level]') ?? [])];
  headings.find((heading) => slug(heading.textContent ?? '') === anchor.toLowerCase())?.scrollIntoView();
}

/** The project a wiki is a folder of. */
export interface Around {
  /** Inside the project. Empty if the whole project is the wiki. */
  folder: string;
  /** What lies at a path of the project. */
  kind: (path: string) => 'file' | 'folder' | 'gone' | 'unknown';
}

/** `files` is undefined as long as nobody answered, and not whole if there are too many. */
export function around(folder: string, files: { files: string[]; truncated: boolean } | undefined): Around {
  const known = new Set(files?.files);
  const folders = new Set(files?.files.flatMap(foldersOf));
  const rest = files && !files.truncated ? 'gone' : 'unknown';
  return { folder, kind: (path) => (known.has(path) ? 'file' : folders.has(path) ? 'folder' : rest) };
}

/** GitHub shows the pages of its wiki at `wiki/`. What lies above is not in the wiki, and not on this computer. */
const ON_GITHUB = 'wiki';

/** An address on a page, as a path in the project and as one in the wiki. Null where it leads out of them. */
export function placeOf(folder: string, from: string, address: string) {
  const inner = folder && `${folder}/`;
  const whole = resolvePath(inner + from, address);
  const inside = whole?.startsWith(inner) ? whole.slice(inner.length) : null;
  // `/Home` may begin at the project or at the wiki.
  return { whole, inside: inside ?? (address.startsWith('/') ? resolvePath('', address) : null) };
}

/**
 * Finds the page a link leads to: by its path as in any folder of texts, or
 * by its name alone as in a wiki. Other files of the project are found by
 * their path. Null for the web, and for what cannot be shown here.
 */
export function findPage(
  address: string,
  from: string,
  pages: WikiPage[],
  url: string | null,
  project: Around | null = null,
): PageLink | null {
  let target = address;
  if (url && target.toLowerCase().startsWith(url.toLowerCase())) {
    const rest = target.slice(url.length);
    if (rest && !/^[/#]/.test(rest)) return null;
    target = rest.replace(/^\//, '') || 'Home';
  }
  if (/^([a-z][a-z\d+.-]*:|\/\/)/i.test(target)) return null;
  const cut = target.indexOf('#');
  const anchor = cut < 0 ? '' : decode(target.slice(cut + 1));
  const written = (cut < 0 ? target : target.slice(0, cut)).replace(/\?.*$/, '');
  const path = decode(written);
  if (!path) return { page: from, name: '', anchor };

  const { whole, inside } = placeOf(project?.folder ?? ON_GITHUB, from, written);
  const exact = pages.find((page) => page.path === inside);
  if (exact) return { page: exact.path, name: '', anchor };
  const kind = project && whole !== null ? project.kind(whole) : null;
  const file = { page: null, name: '', anchor, file: whole ?? '' };
  if (kind === 'file' || (kind === 'unknown' && inside === null)) return file;
  // `Set up` may be meant for `guide/Set-up.md`.
  const name = plain(lastPart(withoutEnding(path)));
  const known = pages.find((page) => plain(lastPart(withoutEnding(page.path))) === name);
  if (known) return { page: known.path, name: '', anchor };
  // A page can only be created in the wiki.
  if (inside === null) return kind === 'gone' ? { ...file, gone: true } : null;
  // Pictures, code and other files cannot be created as pages.
  const ending = /\.([a-z\d]{1,8})$/i.exec(path);
  if (ending && withoutEnding(path) === path && !/^\d+$/.test(ending[1]!)) return null;
  return { page: null, name: withoutEnding(inside), anchor };
}

export type FindPage = (address: string) => PageLink | null;

/**
 * Keeps one function for the links of a page as long as it gives the same
 * answers. With another one the page is drawn again, and its pictures with it.
 */
export function steadyLinks() {
  const known = new Map<string, { version: unknown; look: FindPage; said: Map<string, string>; find: FindPage }>();
  /** `version` is another object whenever `look` may give other answers. */
  return (from: string, version: unknown, look: FindPage): FindPage => {
    const old = known.get(from);
    if (old?.version === version) return old!.find;
    if (old && [...old.said].every(([address, said]) => JSON.stringify(look(address)) === said)) {
      Object.assign(old, { version, look });
      return old.find;
    }
    const fresh = {
      version,
      look,
      said: new Map<string, string>(),
      find: (address: string) => {
        const link = fresh.look(address);
        fresh.said.set(address, JSON.stringify(link));
        return link;
      },
    };
    known.set(from, fresh);
    return fresh.find;
  };
}
