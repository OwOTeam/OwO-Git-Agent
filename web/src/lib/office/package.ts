import { ApiError } from '../../api/client';
import { mimeOf } from '../formats';
import { Archive } from './zip';

/** Where a part points to: another part, or an address on the internet. */
interface Relation {
  type: string;
  target: string;
  external: boolean;
}

/** An Office file whose parts are read as XML when they are needed. */
export class Package {
  private constructor(private readonly archive: Archive) {}

  static async open(blob: Blob): Promise<Package> {
    return new Package(await Archive.open(blob));
  }

  async xml(name: string): Promise<Element | null> {
    const bytes = await this.archive.read(name);
    if (!bytes) return null;
    // The first bytes say whether it is UTF-8 or UTF-16.
    const wide = (bytes[0] === 0xff && bytes[1] === 0xfe) || (bytes[0] === 0xfe && bytes[1] === 0xff);
    const text = new TextDecoder(wide ? (bytes[0] === 0xff ? 'utf-16le' : 'utf-16be') : 'utf-8').decode(bytes);
    const root = new DOMParser().parseFromString(text, 'text/xml').documentElement;
    if (root.getElementsByTagName('parsererror').length || root.tagName === 'parsererror') {
      throw new ApiError('preview_failed', name);
    }
    return root;
  }

  /** The main part, which has another name in some programs. */
  async main(): Promise<string> {
    const relations = await this.relations('');
    const found = [...relations.values()].find((relation) => relation.type === 'officeDocument');
    if (!found) throw new ApiError('preview_failed', 'no document inside');
    return found.target;
  }

  /** What a part points to, by the ids it uses. */
  async relations(part: string): Promise<Map<string, Relation>> {
    const cut = part.lastIndexOf('/') + 1;
    const folder = part.slice(0, cut);
    const root = await this.xml(`${folder}_rels/${part.slice(cut)}.rels`);
    const found = new Map<string, Relation>();
    for (const item of root ? all(root, 'Relationship') : []) {
      const target = item.getAttribute('Target') ?? '';
      const external = item.getAttribute('TargetMode') === 'External';
      found.set(item.getAttribute('Id') ?? '', {
        type: (item.getAttribute('Type') ?? '').replace(/^.*\//, ''),
        target: external ? target : resolve(folder, target),
        external,
      });
    }
    return found;
  }

  sum(part: string): number | undefined {
    return this.archive.sum(part);
  }

  async picture(part: string): Promise<Blob> {
    const bytes = await this.archive.read(part);
    if (!bytes) throw new ApiError('file_missing', part);
    return new Blob([bytes], { type: mimeOf(part) });
  }

  /** Names and contents of parts, to notice changes that are not shown. */
  sums(wanted: RegExp): string {
    const names = this.archive.names().filter((name) => wanted.test(name));
    return names.map((name) => this.archive.sum(name)).sort().join();
  }
}

function resolve(folder: string, target: string): string {
  const parts = target.startsWith('/') ? [] : folder.split('/').filter(Boolean);
  for (const part of target.split('/')) {
    if (part === '..') parts.pop();
    else if (part && part !== '.') parts.push(part);
  }
  return parts.join('/');
}

/* Office writes the same elements with different prefixes, so only the names
   behind them count. */
export const all = (element: Element, name: string) => [...element.getElementsByTagNameNS('*', name)];
export const kids = (element: Element | null | undefined, name: string) =>
  element ? [...element.children].filter((child) => child.localName === name) : [];
export const kid = (element: Element | null | undefined, ...path: string[]): Element | undefined =>
  path.reduce<Element | undefined>((at, name) => kids(at, name)[0], element ?? undefined);

/** An attribute, whatever its prefix. */
export function attribute(element: Element | null | undefined, name: string): string | null {
  if (!element) return null;
  return element.getAttribute(name) ?? [...element.attributes].find((item) => item.localName === name)?.value ?? null;
}

/** `<w:b/>` is on, `<w:b w:val="0"/>` is off. */
export function isOn(element: Element | undefined): boolean {
  return element !== undefined && !['0', 'false', 'off', 'none'].includes(attribute(element, 'val') ?? '');
}

export const escapeHtml = (text: string) =>
  text.replace(/[&<>"]/g, (letter) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[letter]!);
