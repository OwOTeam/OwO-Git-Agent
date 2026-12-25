import { describe, expect, it } from 'vitest';
import type { Loss, Standing, Submodule } from '../src/api/submodules';
import {
  asSeen,
  canAdvance,
  canRedirect,
  canRemove,
  canStage,
  describeLoss,
  folderFrom,
  hasWork,
  hurdleOf,
  isBehind,
} from '../src/lib/submodules';

const address = (host: string) => ({ url: `https://${host}/icons.git`, host, encrypted: true });
const one = (standing: Standing, more: Partial<Submodule> = {}): Submodule => ({
  path: 'icons',
  standing,
  noted: 'b2',
  open: 'a1',
  branch: null,
  address: address('example.com'),
  written: null,
  declared: '../icons.git',
  offered: null,
  elsewhere: false,
  contact: false,
  problem: null,
  changed: 0,
  changes: [],
  untracked: 0,
  operation: null,
  inner: 0,
  ...more,
});

describe('submodules', () => {
  it('follow the project unless somebody works in them', () => {
    expect(isBehind(one({ is: 'missing' }))).toBe(true);
    expect(isBehind(one({ is: 'older', by: 1 }, { branch: 'main' }))).toBe(true);
    // After going back to an older branch of the project.
    expect(isBehind(one({ is: 'newer', by: 1 }))).toBe(true);
    expect(isBehind(one({ is: 'newer', by: 1 }, { branch: 'main' }))).toBe(false);
    expect(isBehind(one({ is: 'same' }))).toBe(false);
    expect(isBehind(one({ is: 'conflict' }))).toBe(false);
  });

  it('say what is in the way, the most important first', () => {
    expect(hurdleOf(one({ is: 'older', by: 1 }))).toBeNull();
    expect(hurdleOf(one({ is: 'older', by: 1 }, { untracked: 3 }))).toBeNull();
    expect(hurdleOf(one({ is: 'older', by: 1 }, { changed: 1 }))).toBe('changes');
    expect(hurdleOf(one({ is: 'conflict' }, { changed: 1 }))).toBe('conflict');
  });

  it('name an address only if it matters', () => {
    expect(asSeen(one({ is: 'older', by: 1 })).url).toBeNull();
    expect(asSeen(one({ is: 'missing' }, { contact: true })).url).toBe('https://example.com/icons.git');
    const moved = one({ is: 'same' }, { offered: address('example.org') });
    expect(asSeen(moved).url).toBe('https://example.org/icons.git');
    expect(hasWork(moved)).toBe(true);
    expect(hasWork(one({ is: 'same' }))).toBe(false);
  });

  it('suggest the folder that Git would take', () => {
    const cases = {
      'https://example.com/ann/icons.git': 'icons',
      'git@example.com:ann/图标.git/': '图标',
      'git@example.com:icons': 'icons',
      ' ../icons ': 'icons',
      '../..': '',
      '': '',
    };
    for (const [url, folder] of Object.entries(cases)) expect(folderFrom(url), url).toBe(folder);
  });

  it('offer only what can be done with them', () => {
    const can = (it: Submodule) => [canAdvance(it), canRedirect(it), canRemove(it)];
    expect(can(one({ is: 'same' }))).toEqual([true, true, true]);
    expect(can(one({ is: 'missing' }, { open: null }))).toEqual([false, true, true]);
    expect(can(one({ is: 'conflict' }))).toEqual([false, false, false]);
    expect(can(one({ is: 'same' }, { operation: 'merge' }))).toEqual([false, true, false]);
    expect(can(one({ is: 'same' }, { offered: address('example.org') }))).toEqual([false, true, true]);
    expect(can(one({ is: 'missing' }, { open: null, problem: 'no_address', declared: null }))).toEqual([false, false, true]);
  });

  it('can only be staged with another commit', () => {
    const file = { path: 'icons', old_path: null, kind: 'modified' as const };
    expect(canStage(file)).toBe(true);
    expect(canStage({ ...file, submodule: { commit: true, changes: true, untracked: false } })).toBe(true);
    expect(canStage({ ...file, submodule: { commit: false, changes: true, untracked: false } })).toBe(false);
  });
});

describe('what would be lost', () => {
  const nothing = { path: 'icons', commits: 0, files: 0, backups: 0, ignored: [], more_ignored: false, state: '' };
  const said = (more: Partial<Loss>) => describeLoss((key, values) => `${key} ${Object.values(values ?? {}).join(' ')}`, { ...nothing, ...more });

  it('names everything that is nowhere else', () => {
    const all = said({ commits: 1, files: 2, backups: 3, ignored: ['.env'] });
    for (const part of ['loss_commits 1', 'loss_files 2', 'loss_backups 3', 'loss_ignored .env']) expect(all).toContain(part);
    expect(said({ backups: 1 })).not.toMatch(/commits|files|ignored/);
  });

  it('says when there are more ignored files', () => {
    const many = ['a', 'b', 'c', 'd', 'e', 'f'];
    expect(said({ ignored: many })).toMatch(/a, b, c, d, e, …$/);
    expect(said({ ignored: ['a'], more_ignored: true })).toMatch(/a, …$/);
    expect(said({ ignored: ['a'] })).toMatch(/ a$/);
  });
});
