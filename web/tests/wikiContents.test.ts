import { describe, expect, it } from 'vitest';
import type { WikiPage } from '../src/api/types';
import { treeKey } from '../src/lib/treeKeys';
import { contentsOf, readContents, type Entry } from '../src/lib/wikiContents';

/** `Title>address` with what is below in brackets. */
const show = (entries: Entry[] | null): string =>
  (entries ?? [])
    .map(({ title, address, page, children }) => `${title}${address ?? page ? `>${address ?? page}` : ''}${children.length ? `(${show(children)})` : ''}`)
    .join(' ');

describe('contents of a wiki', () => {
  it('reads bold lines as groups, as most authors write them', () => {
    const text = '**[Home](Home)**\n\n**Start**\n\n- [Set up](Set-up)\n- [First steps](First-steps)\n\n**Use**\n\n- [Backups & more](Backups)\n';
    expect(show(readContents(text))).toBe('Home>Home Start(Set up>Set-up First steps>First-steps) Use(Backups & more>Backups)');
  });

  it('reads headings, lists in lists and links of a wiki', () => {
    const text = '# Shop\n\n## Guides\n* [[Set up]]\n* Systems\n  * [[On Linux|Linux]]\n  * [Windows](Windows.md)\n\n## Web\n[Site](https://example.com) | [[FAQ]]\n';
    expect(show(readContents(text))).toBe(
      'Shop(Guides(Set up>Set up Systems(On Linux>Linux Windows>Windows.md)) Web(Site>https://example.com FAQ>FAQ))',
    );
  });

  it('keeps words without a link, and shows nothing written that leads nowhere', () => {
    expect(show(readContents('Welcome!\n\n- [Home](Home) – begin here\n- soon\n'))).toBe('Welcome! Home>Home soon');
    for (const text of ['', 'Only words\n\n- and a list\n', '<!-- [Home](Home) -->\n', '```\n[Home](Home)\n```\n']) {
      expect(readContents(text), text).toBeNull();
    }
  });

  it('makes groups of folders where nobody wrote contents', () => {
    const page = (path: string, kind: WikiPage['kind'] = 'page') => ({ path, kind, title: path.split('/').at(-1)!.replace('.md', '') }) as WikiPage;
    const pages = [page('FAQ.md'), page('guide/Linux.md'), page('guide/more/Tips.md'), page('Home.md', 'home'), page('guide/Mac.md')];
    expect(show(contentsOf(pages))).toBe('Home>Home.md FAQ>FAQ.md guide(Linux>guide/Linux.md more(Tips>guide/more/Tips.md) Mac>guide/Mac.md)');
  });
});

it('moves through a tree with the usual keys', () => {
  const rows = [
    { id: 'a', depth: 0, folder: true, open: true },
    { id: 'b', depth: 1, folder: false, open: false },
    { id: 'c', depth: 0, folder: true, open: false },
  ];
  const press = (key: string, at: number) => {
    let did = '';
    const known = treeKey(key, rows, rows[at]!, {
      go: (row) => (did = `go ${row?.id}`),
      toggle: (row) => (did = `toggle ${row.id}`),
      press: (row) => (did = `press ${row.id}`),
    });
    return known ? did : null;
  };
  expect([press('ArrowRight', 0), press('ArrowRight', 1), press('ArrowRight', 2)]).toEqual(['go b', '', 'toggle c']);
  expect([press('ArrowLeft', 0), press('ArrowLeft', 1), press('End', 0)]).toEqual(['toggle a', 'go a', 'go c']);
  expect([press(' ', 1), press('x', 1)]).toEqual(['press b', null]);
});
