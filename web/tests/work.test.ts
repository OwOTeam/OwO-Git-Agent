import { readdirSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import type { NewRule } from '../src/api/ignore';
import type { WikiPage } from '../src/api/types';
import { FOLDER_ICONS, folderIcon } from '../src/lib/fileIcon';
import { fileLines, readText, stamp, unify } from '../src/lib/lines';
import { readBlocks } from '../src/lib/markdown';
import { waysToIgnore } from '../src/lib/newRule';
import { buildTree, countAt, countInside, filesIn, findFiles, foldersOf, openFolders, rowFor, rowId, visibleRows } from '../src/lib/tree';
import { around, findPage, placeOf, slug, steadyLinks } from '../src/lib/wiki';

const FILES = ['README.md', 'src/main/java/App.java', 'src/main/java/Zoo.java', 'docs/a10.md', 'docs/a9.md', 'a/one.txt', 'a/b/two.txt'];

describe('the tree of files', () => {
  it('puts folders first and joins those with a single folder inside', () => {
    const rows = visibleRows(buildTree(FILES), new Set(['src/main/java', 'docs']));
    expect(rows.map((row) => `${' '.repeat(row.depth)}${row.name}`)).toEqual([
      'a', 'docs', ' a9.md', ' a10.md', 'src/main/java', ' App.java', ' Zoo.java', 'README.md',
    ]);
    expect(rows.find((row) => row.name === 'src/main/java')?.path).toBe('src/main/java');
  });

  it('marks what Git leaves out and keeps ignored folders apart', () => {
    const ignored = ['.env', 'dist/', 'dist/deep/', 'web/cache/'];
    const rows = visibleRows(buildTree(['web/app.ts'], ignored), new Set(['dist', 'web']), new Set(ignored));
    // `dist/deep` is not one row: what is in `dist` is only read once it is open.
    expect(rows.map((row) => `${' '.repeat(row.depth)}${row.name}${row.ignored ? ' I' : ''}`)).toEqual([
      'dist I', ' deep I', 'web', ' cache I', ' app.ts', '.env I',
    ]);
  });

  it('finds files by parts of the path, hits in the name first', () => {
    expect(findFiles(FILES, 'a java', 9)).toEqual(['src/main/java/App.java', 'src/main/java/Zoo.java']);
    expect(findFiles(['one/x.ts', 'x/one.ts'], 'one', 9)).toEqual(['x/one.ts', 'one/x.ts']);
    expect(foldersOf('a/b/two.txt')).toEqual(['a', 'a/b']);
    expect(foldersOf('README.md')).toEqual([]);
  });

  it('offers one folder at a time when something new is ignored', () => {
    const rule = (scope: NewRule['scope'], text: string, folder: string | null = null) => ({ scope, folder, rule: text, text });
    const atTop = [rule('file', '/a/b/c.js'), rule('ending', '*.js'), rule('folder', '/a/', 'a/'), rule('folder', '/a/b/', 'a/b/')];
    const shown = (rules: NewRule[], folder: string | null) => waysToIgnore(rules, folder).ways.map((one) => one.rule);
    // The folder that the file is in, until somebody chooses.
    expect(shown(atTop, null)).toEqual(['/a/b/c.js', '*.js', '/a/b/']);
    expect(shown(atTop, 'a/')).toEqual(['/a/b/c.js', '*.js', '/a/']);
    expect(waysToIgnore(atTop, 'a/').folders).toHaveLength(2);
    // The same folder in another file with rules, and one that this file cannot name.
    const further = [rule('file', '/b/c.js'), rule('folder', '/b/', 'a/b/')];
    expect(shown(further, 'a/b/')).toEqual(['/b/c.js', '/b/']);
    expect(shown(further, 'a/')).toEqual(['/b/c.js', '/b/']);
    expect(shown([rule('file', '/c.js')], 'a/')).toEqual(['/c.js']);
    expect(waysToIgnore([], null)).toEqual({ ways: [], folders: [] });
  });

  it('tells a file from a folder that took its name', () => {
    const rows = visibleRows(buildTree(['notes', 'notes/first.md']), new Set(['notes']));
    expect(rows.map((row) => row.path)).toEqual(['notes', 'notes/first.md', 'notes']);
    expect(rows.map(rowId)).toEqual(['notes/', 'notes/first.md', 'notes']);
  });

  it('counts the files in a folder and in all folders below it', () => {
    const counts = countInside(['src/main/App.java', 'src/main/util/Text.java', 'src/x.ts', 'README.md']);
    expect(Object.fromEntries(counts)).toEqual({ src: 3, 'src/main': 2, 'src/main/util': 1 });
  });

  it('has a picture for every folder it names', () => {
    const there = new Set(readdirSync(join(import.meta.dirname, '../node_modules/material-icon-theme/icons')));
    expect(FOLDER_ICONS.filter((icon) => !there.has(`${icon}.svg`))).toEqual([]);
    expect([folderIcon('src/main', true), folderIcon('other', false)]).toEqual(['folder-src-open', 'folder']);
  });
});

describe('a whole file as lines', () => {
  it('keeps the difference between an ended and an open last line', () => {
    expect(fileLines('a\nb\n', true)).toEqual(['a', 'b']);
    expect(fileLines('a\nb', false)).toEqual(['a', 'b']);
    // Typed at the end of a file whose last line had no end.
    expect(fileLines('a\n', false)).toEqual(['a', '']);
    expect(fileLines('', false)).toEqual([]);
    expect(unify('a\r\nb')).toBe('a\nb');
  });

  it('refuses what is not text', () => {
    const bytes = (...values: number[]) => new Uint8Array(values).buffer;
    expect(readText(bytes(0x68, 0x69))).toBe('hi');
    expect(readText(bytes(0x68, 0))).toBeNull();
    expect(readText(bytes(0xff, 0xfe, 0x68))).toBeNull();
    // The same length, but not the same.
    expect(stamp(bytes(1, 2))).not.toBe(stamp(bytes(2, 1)));
  });
});

describe('links in a wiki', () => {
  const page = (path: string): WikiPage => ({ path, title: path, kind: 'page', format: 'markdown' });
  const pages = [page('Home.md'), page('Linux-部署.md'), page('guide/Set-up.md'), page('v1.0.md')];
  const url = 'https://github.com/ann/demo/wiki';
  const to = (address: string, from = 'Home.md') => findPage(address, from, pages, url);

  it('lead to pages by name, path or address', () => {
    expect(to('Linux-部署')?.page).toBe('Linux-部署.md');
    expect(to('linux%20部署#Teil-1')).toEqual({ page: 'Linux-部署.md', name: '', anchor: 'Teil-1' });
    expect(to('set up')?.page).toBe('guide/Set-up.md');
    expect(to('../Home.md', 'guide/Set-up.md')?.page).toBe('Home.md');
    expect(to(`${url}/Set-up`)?.page).toBe('guide/Set-up.md');
    expect(to(url)?.page).toBe('Home.md');
    expect(to('v1.0')?.page).toBe('v1.0.md');
    expect(to('#here')).toEqual({ page: 'Home.md', name: '', anchor: 'here' });
  });

  it('offer missing pages, but not files and other sites', () => {
    expect(to('New page')).toEqual({ page: null, name: 'New page', anchor: '' });
    expect(to('image.png')).toBeNull();
    expect(to('https://example.com/Home')).toBeNull();
    expect(to('https://github.com/ann/demo/wikipedia')).toBeNull();
    expect(to('javascript:alert(1)')).toBeNull();
  });

  describe('that leave its folder', () => {
    const files = ['docs/DESIGN.md', 'docs/a b.png', 'docs/wiki/Home.md', 'docs/wiki/guide/Set-up.md', 'docs/wiki/LICENSE', 'src/main.ts'];
    const project = around('docs/wiki', { files, truncated: false });
    const out = (address: string, from = 'Home.md', near = project) => findPage(address, from, pages, url, near);

    it('open the file if the project has it', () => {
      expect(out('../DESIGN.md#Teil-1')).toEqual({ page: null, name: '', anchor: 'Teil-1', file: 'docs/DESIGN.md' });
      expect(out('../../src/main.ts')?.file).toBe('src/main.ts');
      expect(out('../../DESIGN.md', 'guide/Set-up.md')?.file).toBe('docs/DESIGN.md');
      expect(out('../a%20b.png?raw=1')?.file).toBe('docs/a b.png');
      expect(out('/docs/DESIGN.md')?.file).toBe('docs/DESIGN.md');
      // A name alone does not make it a page, wherever the file lies.
      expect(out('LICENSE')?.file).toBe('docs/wiki/LICENSE');
      expect(out('../wiki/Home.md')?.page).toBe('Home.md');
    });

    it('say so if there is no such file, and never offer a page', () => {
      expect(out('../PLAN.md')).toMatchObject({ page: null, file: 'docs/PLAN.md', gone: true });
      expect(out('../PLAN')).toMatchObject({ file: 'docs/PLAN', gone: true });
      // Nobody knows yet, or there are too many to know: opening it will tell.
      for (const list of [undefined, { files, truncated: true }]) {
        const link = out('../PLAN.md', 'Home.md', around('docs/wiki', list));
        expect(link?.file).toBe('docs/PLAN.md');
        expect(link?.gone).toBeUndefined();
      }
    });

    it('lead nowhere outside the project, from the wiki of GitHub, and to folders', () => {
      expect(out('../../../other.md')).toBeNull();
      expect(out('../../src')).toBeNull();
      expect(to('../DESIGN.md')).toBeNull();
      expect(to('../../blob/main/src/main.ts')).toBeNull();
      expect(to('../wiki/Set-up')?.page).toBe('guide/Set-up.md');
      expect(findPage('../other.md', 'Home.md', pages, url, around('', { files: ['Home.md'], truncated: false }))).toBeNull();
    });

    it('still offer pages that are to be written in the wiki', () => {
      expect(out('New page')).toEqual({ page: null, name: 'New page', anchor: '' });
      expect(out('Next.md', 'guide/Set-up.md')).toEqual({ page: null, name: 'guide/Next', anchor: '' });
      expect(out('../Next.md', 'guide/Set-up.md')).toEqual({ page: null, name: 'Next', anchor: '' });
      expect(out('image.png')).toBeNull();
    });

    it('know the place of a picture', () => {
      expect(placeOf('docs/wiki', 'guide/Set-up.md', '../a.png')).toEqual({ whole: 'docs/wiki/a.png', inside: 'a.png' });
      expect(placeOf('docs/wiki', 'Home.md', '../a.png')).toEqual({ whole: 'docs/a.png', inside: null });
      expect(placeOf('', 'Home.md', '../a.png')).toEqual({ whole: null, inside: null });
    });
  });

  it('stay the same function until an answer changes', () => {
    const links = steadyLinks();
    const answer = (file: string) => () => ({ page: null, name: '', anchor: '', file });
    const first = links('Home.md', 1, answer('a'));
    first('x');
    expect(links('Home.md', 1, answer('b'))).toBe(first);
    expect(links('Home.md', 2, answer('a'))).toBe(first);
    const second = links('Home.md', 3, answer('b'));
    expect(second).not.toBe(first);
    expect(second('x')?.file).toBe('b');
    expect(links('Other.md', 3, answer('b'))).not.toBe(second);
  });

  it('are written in two ways', () => {
    const [block] = readBlocks('See [[Set up]] and [[the start|Home]] or `[[x]]`.', 'wiki');
    expect(block!.html).toContain('<a href="Set up">Set up</a>');
    expect(block!.html).toContain('<a href="Home">the start</a>');
    expect(block!.html).toContain('<code>[[x]]</code>');
    expect(readBlocks('[[<b>|"x]]', 'wiki')[0]!.html).toContain('<a href="&#34;x">&#60;b&#62;</a>');
    expect(readBlocks('[[Set up]]')[0]!.html).not.toContain('<a');
    expect(slug(' Was ist neu? (Teil 1) ')).toBe('was-ist-neu-teil-1');
  });
});

it('what is folded stays so, also when it is the last folder in there', () => {
  const rows = (files: string[], folds: Record<string, boolean>) => visibleRows(buildTree(files), openFolders(countInside(files).keys(), folds));
  const names = (files: string[], folds: Record<string, boolean>) => rows(files, folds).map((row) => row.name);
  expect(names(['src/a.ts', 'src/lib/b.ts'], {})).toEqual(['src', 'lib', 'b.ts', 'a.ts']);
  expect(names(['src/a.ts', 'src/lib/b.ts'], { src: false })).toEqual(['src']);
  // `a.ts` was staged. Now both folders share a row.
  expect(names(['src/lib/b.ts'], { src: false })).toEqual(['src/lib']);
});

it('a file in a folded folder is seen on that folder', () => {
  const files = ['src/a.ts', 'src/lib/b.ts'];
  const rows = visibleRows(buildTree(files), openFolders(countInside(files).keys(), { 'src/lib': false }));
  expect(rowFor(rows, 'src/a.ts')).toMatchObject({ path: 'src/a.ts', folder: false });
  expect(rowFor(rows, 'src/lib/b.ts')).toMatchObject({ path: 'src/lib', folder: true });
  expect(rowFor(rows, 'gone.ts')).toBeUndefined();
  // Files that are not in the list count for the folder that is closest to them.
  expect([...countAt(rows, ['src/lib/deep/x.ts', 'src/y.ts', 'src/other/z.ts', 'top.ts'])]).toEqual([['src/lib', 1], ['src', 2]]);
});

it('takes the files of one folder, and not those of its neighbour', () => {
  const files = ['src/a.ts', 'src/lib/b.ts', 'src-old/c.ts', 'src'].map((path) => ({ path }));
  expect(filesIn('src', files).map(({ path }) => path)).toEqual(['src/a.ts', 'src/lib/b.ts']);
});
