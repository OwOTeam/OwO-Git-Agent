import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { PathSearch } from '../src/features/files/PathSearch';
import { LanguageProvider } from '../src/i18n';
import { buildTree, countInside, filesIn, visibleRows } from '../src/lib/tree';
import { canSearchPaths, matchingPaths } from '../src/logic/changedTree';
import { KitProvider, type Kit } from '../src/parts/kit';

const paths = (...files: string[]) => files.map((path) => ({ path }));

vi.mock('../src/lib/appearance', () => ({ isMoving: () => false }));

describe('searching a path list', () => {
  it('offers search above eight files', () => {
    expect([0, 8, 9, 6000].map(canSearchPaths)).toEqual([false, false, true, true]);
  });

  it('keeps entered text on screen if the list drops below the threshold', () => {
    const render = (count: number, query = '') => renderToStaticMarkup(
      createElement(LanguageProvider, { language: 'en', children: createElement(
        KitProvider, { value: { names: { input: 'input' } } as Kit },
        createElement(PathSearch, { count, query, setQuery: () => {} }),
      ) }),
    );
    expect(render(8)).not.toContain('type="search"');
    expect(render(9)).toContain('aria-label="Find in this list"');
    expect(render(7, 'cache')).toContain('value="cache"');
  });

  it('matches every word anywhere in a path and keeps the file metadata', () => {
    const sameName = { path: 'docs/Settings-Test.md', text: '# rule' };
    const inFolder = { path: 'SRC/Settings/deep/test.ts', text: '*.log' };
    const files = [inFolder, sameName, { path: 'src/Settings/other.ts', text: '' }];
    expect(matchingPaths(files, '  tEsT\t SETTINGS ')).toEqual([sameName, inFolder]);
    expect(matchingPaths(files, 'settings missing')).toEqual([]);
    expect(matchingPaths(files, '')).toBe(files);
  });

  it('includes files beyond the first 500 and keeps unrelated files out of folder actions', () => {
    const files = [
      ...paths(...Array.from({ length: 5997 }, (_, index) => `vendor/pkg-${index}/other.log`)),
      ...paths('app/cache/nested/client.log', 'app/cache/server.log', 'app/cache/keep.txt'),
    ];
    const matches = matchingPaths(files, 'CACHE .LOG');
    const found = matches.map((file) => file.path);
    const rows = visibleRows(buildTree(found), new Set(countInside(found).keys()));
    expect(rows.map(({ name }) => name)).toEqual(['app/cache', 'nested', 'client.log', 'server.log']);
    expect(rows.filter((row) => row.folder).every((row) => row.open)).toBe(true);
    expect(filesIn('app/cache', matches)).toEqual(paths('app/cache/nested/client.log', 'app/cache/server.log'));
    expect(filesIn('app/cache/nested', matches)).toEqual(paths('app/cache/nested/client.log'));
  });
});
