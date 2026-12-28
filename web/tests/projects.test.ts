import { expect, it, vi } from 'vitest';
import { newPaths, projectFolders, projectStep } from '../src/logic/projects';

// These hooks need a browser, the choices themselves do not.
vi.mock('../src/logic/adding', () => ({}));
vi.mock('../src/logic/shell', () => ({}));
vi.mock('../src/logic/trees', () => ({}));

const shop = { path: '/work/shop', added: false };
const old = { path: '/work/orders', added: true };

it('a typed path comes before Next, even with other projects on the list', () => {
  for (const hasProjects of [false, true]) {
    expect(projectStep(' /work ', null, hasProjects)).toBe('find');
    expect(projectStep('/work', [], hasProjects)).toBe('find');
    expect(projectStep('/work', [old, shop], hasProjects)).toBe('add');
    // Sublime Merge can offer projects without typing a path.
    expect(projectStep('', [shop], hasProjects)).toBe('add');
  }
  expect(projectStep(' ', null, false)).toBe('later');
  expect(projectStep('', null, true)).toBe('next');
  expect(projectStep('/work', [old], true)).toBe('next');
  // The added project is marked here before the sidebar finishes refreshing.
  expect(projectStep('/work', [old], false)).toBe('next');
});

it('selects only the projects not already on the list', () => {
  const other = { path: '/archive/shop', added: false };
  expect([...newPaths([old, shop, other])]).toEqual([shop.path, other.path]);
  expect([...newPaths([old])]).toEqual([]);
});

it('shows each parent once while preserving exact paths, also for identical names', () => {
  const other = { path: '/archive/shop/', added: false };
  expect(projectFolders([shop, other, old])).toEqual([
    ['/work/', [{ ...shop, name: 'shop' }, { ...old, name: 'orders' }]],
    ['/archive/', [{ ...other, name: 'shop' }]],
  ]);
});

it('distinguishes Windows separators from backslashes in a Unix folder name', () => {
  const windows = { path: 'D:\\work\\shop', added: false };
  const unix = { path: '/work/a\\b', added: false };
  expect(projectFolders([windows, unix])).toEqual([
    ['D:\\work\\', [{ ...windows, name: 'shop' }]],
    ['/work/', [{ ...unix, name: 'a\\b' }]],
  ]);
});
