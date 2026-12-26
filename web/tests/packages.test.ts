import { describe, expect, it } from 'vitest';
import type { Package, PackageGroup, PackagesView } from '../src/api/packages';
import { addUp, LIMITS, MANAGERS, nextStep, noLicences, search, sentences, systemNames } from '../src/lib/packages';

const one = (name: string, more: Partial<Package> = {}): Package => ({
  name,
  version: '1.0.0',
  licence: 'MIT',
  direct: false,
  probable: false,
  pinned: false,
  only_dev: false,
  script: false,
  asked: [],
  aliases: [],
  origin: 'registry',
  systems: { only: [], except: [] },
  ...more,
});

const group = (folder: string, packages: Package[], more: Partial<PackageGroup> = {}): PackageGroup => ({
  kind: 'npm',
  folder,
  files: [],
  direct: packages.filter((item) => item.direct).length,
  brought: packages.filter((item) => !item.direct).length,
  own: 0,
  packages,
  left_out: 0,
  troubles: [],
  ...more,
});

const view = (groups: PackageGroup[], more: Partial<PackagesView> = {}): PackagesView => ({
  groups,
  others: [],
  bare: 0,
  cut: false,
  left_out: 0,
  ...more,
});

describe('packages', () => {
  const web = group('web', [one('react', { direct: true }), one('scheduler'), one('@types/react')]);
  const tool = group('tool', [one('lodash', { direct: true, aliases: ['old-lodash'] })]);

  it('adds up all groups, and says when something is missing', () => {
    expect(addUp(view([web, tool]))).toEqual({ direct: 2, brought: 2, partly: false });
    const trouble = { path: 'a', code: 'packages_unreadable', detail: '1' };
    expect(addUp(view([web, group('a', [], { troubles: [trouble] })])).partly).toBe(true);
    // These only say which file the list comes from.
    for (const code of ['packages_lock_unused', 'packages_lock_beside', 'packages_lock_missing']) {
      const used = { path: 'a', code, detail: 'b' };
      expect(addUp(view([group('a', [], { troubles: [used] })])).partly).toBe(false);
    }
    expect(addUp(view([web], { cut: true })).partly).toBe(true);
    expect(addUp(view([web], { left_out: 1 })).partly).toBe(true);
    // Another language is no reason to say that there are no packages.
    expect(addUp(view([], { others: [{ name: 'Python', files: ['setup.py'], count: 1 }] })).partly).toBe(true);
  });

  it('counts what is too much for the list, too', () => {
    expect(addUp(view([group('web', [], { direct: 3, brought: 40_000, left_out: 40_003 })])).brought).toBe(40_000);
  });

  it('finds names by their parts, also the ones the project uses', () => {
    const names = (text: string) =>
      search([web, tool], text).map((hits) => [hits.group.folder, ...[...hits.direct, ...hits.brought].map((item) => item.name)]);
    expect(names('REACT')).toEqual([['web', 'react', '@types/react']]);
    expect(names('react types')).toEqual([['web', '@types/react']]);
    expect(names('old')).toEqual([['tool', 'lodash']]);
    expect(names('nothing')).toEqual([]);
    // Without a search, a group with nothing in it stays.
    expect(search([group('empty', [])], ' ')).toHaveLength(1);
  });

  it('says once what nobody knows about any of them', () => {
    const unknown = [one('serde', { licence: null }), one('syn', { licence: null })];
    expect(noLicences(group('', unknown))).toBe(true);
    expect(noLicences(group('', [...unknown, one('itoa')]))).toBe(false);
  });

  it('has a name for every kind, and says what its files leave out', () => {
    expect(Object.values(MANAGERS)).toEqual(['npm', 'pnpm', 'Yarn', 'Cargo', 'Go', 'Dart']);
    // Only npm writes everything down.
    expect(Object.entries(LIMITS).filter(([, text]) => text === null)).toEqual([['npm', null]]);
  });

  it('names systems as people know them', () => {
    expect(systemNames(['macos', 'windows', 'plan9'])).toBe('macOS, Windows, plan9');
  });

  it('shows more in steps, but not more than there is', () => {
    expect(nextStep(50, 384, 200)).toBe(250);
    expect(nextStep(250, 384, 200)).toBe(384);
  });

  it('puts a space between sentences only where the language has one', () => {
    expect(sentences('One.', 'Two.')).toBe('One. Two.');
    expect(sentences('一。', false, '二。')).toBe('一。二。');
  });
});
