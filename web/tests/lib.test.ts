import { describe, expect, it } from 'vitest';
import type { Commit, Project } from '../src/api/types';
import { filterProjects, groupProjects } from '../src/lib/filter';
import { layoutGraph } from '../src/lib/graph';

const commit = (id: string, ...parents: string[]) => ({ id, parents }) as Commit;

describe('layoutGraph', () => {
  it('keeps a straight history in one column', () => {
    const rows = layoutGraph([commit('c', 'b'), commit('b', 'a'), commit('a')]);
    expect(rows.map((row) => row.column)).toEqual([0, 0, 0]);
    expect(rows.map((row) => row.width)).toEqual([1, 1, 1]);
    expect(rows[2]!.outgoing).toEqual([]);
  });

  it('opens a column for a merged branch and closes it again', () => {
    const rows = layoutGraph([commit('m', 'b', 'x'), commit('x', 'a'), commit('b', 'a'), commit('a')]);
    expect(rows[0]!.outgoing).toEqual([0, 1]);
    expect(rows[1]).toMatchObject({ column: 1, passing: [[0, 0]], outgoing: [1] });
    expect(rows[2]).toMatchObject({ column: 0, outgoing: [1] });
    expect(rows[3]).toMatchObject({ incoming: [1], outgoing: [] });
  });

  it('gives two branch tips their own columns and connects every line', () => {
    const commits = [commit('p', 'a'), commit('q', 'a'), commit('r', 'q', 'a'), commit('a')];
    const rows = layoutGraph(commits);
    expect(rows[0]!.column).not.toBe(rows[1]!.column);
    // Whatever leaves a row at the bottom enters the next one at the top.
    for (let at = 1; at < rows.length; at++) {
      const leaving = new Set([...rows[at - 1]!.passing.map(([, to]) => to), ...rows[at - 1]!.outgoing]);
      const entering = new Set([...rows[at]!.passing.map(([from]) => from), ...rows[at]!.incoming]);
      expect(entering).toEqual(leaving);
    }
  });
});

const project = (name: string, group = '', pinned = false) =>
  ({ id: name, name, group, pinned, path: `/home/me/${group}/${name}` }) as Project;

describe('projects', () => {
  const all = [project('web', 'shop'), project('shop-api', 'work'), project('Äpfel', 'work'), project('notes', '', true)];

  it('finds every word anywhere and prefers the name', () => {
    expect(filterProjects(all, 'shop').map((item) => item.name)).toEqual(['shop-api', 'web']);
    expect(filterProjects(all, 'WORK api').map((item) => item.name)).toEqual(['shop-api']);
    expect(filterProjects(all, '  ')).toBe(all);
  });

  it('puts pinned projects first and sorts by language', () => {
    const { pinned, groups } = groupProjects(all, 'de');
    expect(pinned.map((item) => item.name)).toEqual(['notes']);
    expect(groups.map((group) => group.name)).toEqual(['shop', 'work']);
    expect(groups[1]!.projects.map((item) => item.name)).toEqual(['Äpfel', 'shop-api']);
  });

  it('puts what is part of another project right below it', () => {
    const parts: Record<string, string> = { icons: 'notes', arrows: 'icons', logo: 'web', lost: 'nowhere' };
    const more = ['icons', 'arrows', 'logo', 'lost'].map((name) => project(name, 'parts', name === 'logo'));
    const partOf = ({ id }: Project) => parts[id];
    const { pinned, groups, depth } = groupProjects([...more, ...all], 'en', partOf);
    const names = (projects: Project[]) => projects.map((item) => item.name);
    expect(names(pinned)).toEqual(['notes', 'icons', 'arrows']);
    expect(groups.map((group) => [group.name, ...names(group.projects)])).toEqual([
      ['parts', 'lost'],
      ['shop', 'web', 'logo'],
      ['work', 'Äpfel', 'shop-api'],
    ]);
    expect(Object.fromEntries(depth)).toEqual({ icons: 1, arrows: 2, logo: 1 });
    // While searching, its project can be missing.
    expect(names(groupProjects(more, 'en', partOf).groups[0]!.projects)).toEqual(['icons', 'arrows', 'lost']);
  });
});
