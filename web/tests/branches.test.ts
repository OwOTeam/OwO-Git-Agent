import { describe, expect, it, vi } from 'vitest';
import type { Forecast } from '../src/api/forecast';
import type { Commit, Rehearsal } from '../src/api/types';
import type { Translate } from '../src/i18n';
import { backupBranch, switchFirst, type BackupView } from '../src/logic/branches';
import { branchQuestion, commitQuestion } from '../src/logic/branches.preview';

vi.mock('../src/logic/trees', () => ({}));

const t: Translate = (key, values) => [key, ...Object.values(values ?? {})].join(' ');
const forecast = (result?: Partial<Rehearsal>): Forecast => ({
  seen: 'now', nothing: false, to: [], rehearsal: result ? result as Rehearsal : null,
});

describe('branch rehearsals', () => {
  it.each([true, false])('lists only paths leaving the folder and indicates a partial list (create %s)', (create) => {
    const ask = branchQuestion(t, 'feat/new', [], create);
    const question = ask(forecast({
      files: [{ kind: 'A', path: 'added' }, { kind: 'D', path: 'nested/old' }, { kind: 'M', path: 'edited' }],
      deleted_total: 5,
    }));
    expect(question.groups).toEqual([{ title: 'branch.leave_folder', items: ['nested/old'] }]);
    expect(question.lines).toEqual(['branch.shown 1 5']);
    expect(question.confirm).toBe(create ? 'branch.create_switch feat/new' : 'branch.switch_to feat/new');
    expect(ask(forecast()).groups).toBeUndefined();
  });

  it.each(['pick', 'revert'] as const)('warns first for a known conflict during %s', (action) => {
    const ask = commitQuestion(t, action, { id: '0123456789', subject: 'selected' } as Commit);
    const stopped = ask(forecast({ conflicts: ['a', 'b'] }));
    expect(stopped.lines[0]).toBe('git.resolve_first 2');
    expect(stopped.items).toEqual(['01234567 selected']);
    expect(stopped.confirm).toBe(`git.${action}_conflicts`);
    expect(ask(forecast({ conflicts: [] })).confirm).toBe(`git.${action}`);
    expect(ask(forecast()).confirm).toBe(`git.${action}`);
  });
});

describe('restoring the selected backup', () => {
  const saved: BackupView = {
    id: '1', time: '2026-03-01T10:00:00Z', commit: 'abc', action: 'merge', subject: 'On other: test',
    branch: 'feat/two', branch_exists: true, files: [],
  };

  it('only uses the Git stash subject for older snapshots without a recorded branch', () => {
    expect(backupBranch(saved)).toBe('feat/two');
    const old = { ...saved, branch: '' };
    expect(backupBranch(old)).toBe('');
    expect(backupBranch({ ...old, action: 'discard' })).toBe('other');
    expect(backupBranch({ ...old, action: 'stash', subject: 'WIP on feat/a: note' })).toBe('feat/a');
    expect(backupBranch({ ...old, action: 'stash', subject: 'On (no branch): note' })).toBe('');
  });

  it('asks to switch only for a move of an existing local branch', () => {
    expect(switchFirst(saved, 'main')).toBe(true);
    expect(switchFirst(saved, null)).toBe(true);
    expect(switchFirst(saved, 'feat/two')).toBe(false);
    expect(switchFirst({ ...saved, branch_exists: false }, 'main')).toBe(false);
    for (const action of ['delete', 'switch', 'discard', 'stash', 'push']) {
      expect(switchFirst({ ...saved, action }, 'main')).toBe(false);
    }
  });
});
