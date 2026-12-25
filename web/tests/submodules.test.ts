import { describe, expect, it } from 'vitest';
import type { Loss } from '../src/api/submodules';
import { describeLoss } from '../src/lib/submodules';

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
