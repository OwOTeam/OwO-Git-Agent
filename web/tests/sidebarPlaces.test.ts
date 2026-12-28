import { describe, expect, it } from 'vitest';
import type { Submodule } from '../src/api/submodules';
import type { Project, Summary } from '../src/api/types';
import { filterProjects } from '../src/lib/filter';
import type { TreeRow } from '../src/lib/tree';
import { switchPlaces } from '../src/logic/sidebarMenus.places';
import { moduleRows } from '../src/logic/submodules.tree';

const shop = { id: 'one', name: 'shop', path: 'C:\\work\\store', group: 'Team' } as Project;
const copy = { id: 'two', name: 'fix', path: 'C:\\fix', group: 'Team' } as Project;
const tea = { id: 'three', name: 'my tea', path: 'C:\\work\\store\\libs\\tea', group: 'Team' } as Project;
const family = {
  around: (one: Project) => one === tea ? shop : undefined,
  of: (one: Project) => one === shop ? [{ parent: one.id, project: copy, branch: 'fix/menu', task: false }] : [],
};
const part = { path: 'libs/tea', open: '1234567890', branch: null } as Submodule;
const missing = { path: 'libs/missing', open: null, branch: null } as Submodule;
const parts = [{ parent: shop, modules: [part, missing] }];

describe('switching folders', () => {
  it('searches by parent and branch even outside the project folder without changing saved groups', () => {
    const places = switchPlaces([shop], family, () => ({ branch: 'main' } as Summary), parts);
    const list = [...places.values()].map(({ project }) => project);
    const ids = (query: string) => filterProjects(list, query).map((one) => one.id);
    expect(ids('shop FIX/menu')).toEqual([copy.id]);
    expect(ids('main')).toEqual([shop.id]);
    expect(ids('shop 12345678')).toHaveLength(1);
    expect(ids('missing')).toEqual([]);
    expect(places.get(ids('tea')[0]!)?.add).toBe(part.path);
    expect(shop.group).toBe('Team');
    expect(copy.group).toBe('Team');
  });

  it('keeps already listed modules unique and distinguishes unknown from detached', () => {
    const places = switchPlaces([shop, tea], family, (id) => id === tea.id ? ({ branch: null } as Summary) : undefined, parts);
    expect([...places.keys()]).toEqual([shop.id, copy.id, tea.id]);
    expect(places.get(shop.id)?.branch).toBeUndefined();
    expect(places.get(tea.id)).toMatchObject({ kind: 'module', branch: null, parent: shop });
    expect(places.get(tea.id)?.add).toBeUndefined();
  });

  it('only treats a worktree as detached once Git has read the commit', () => {
    const detached = { ...family, of: () => [{ parent: shop.id, project: copy, branch: null, task: false }] };
    const before = switchPlaces([shop], detached, () => undefined, []);
    expect(before.get(copy.id)?.branch).toBeUndefined();
    const checked = new Map([[copy.id, { branch: null, head: 'abcd98765432' }]]);
    const after = switchPlaces([shop], detached, () => undefined, [], checked);
    expect(after.get(copy.id)?.branch).toBeNull();
    const list = [...after.values()].map(({ project }) => project);
    expect(filterProjects(list, 'shop abcd9876').map((one) => one.id)).toEqual([copy.id]);
  });
});

describe('submodule nodes', () => {
  it('finds both path and name, including a module not downloaded yet', () => {
    const list = [part, missing];
    const paths = (query: string) => moduleRows([], list, query).rows.map(({ path }) => path);
    expect(paths('')).toEqual(['libs/tea', 'libs/missing']);
    expect(paths('LIBS tea')).toEqual(['libs/tea']);
    expect(paths('missing')).toEqual(['libs/missing']);
    expect(paths('tea/file')).toEqual([]);
  });

  it('opens an ordinary file as a file even if the module list is one refresh behind', () => {
    const file = { path: part.path, folder: false } as TreeRow;
    const { rows, modules } = moduleRows([file], [part], 'tea');
    expect(rows).toEqual([file]);
    expect(modules.has(file.path)).toBe(false);
  });
});
