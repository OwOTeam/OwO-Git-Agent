import { describe, expect, it, vi } from 'vitest';
import type { Commit, Project } from '../src/api/types';
import { moveItem } from '../src/lib/order';
import { compareCommits, withSource } from '../src/logic/history';
import { joinRules } from '../src/logic/tidy';

vi.mock('../src/logic/trees', () => ({}));

const commit = (id: string) => ({ id }) as Commit;

describe('choices in history', () => {
  it('passes both full commit ids in the chosen order, even with identical short ids', () => {
    const project = { id: 'one' } as Project;
    const from = '01234567' + 'a'.repeat(32);
    const to = '01234567' + 'b'.repeat(32);
    expect(compareCommits(project, from, to)).toEqual({ kind: 'compare', project, from, to, direct: true });
  });

  it('keeps the original order when the selected commit is in the file history', async () => {
    const page = [commit('new'), commit('old')];
    const read = vi.fn(async (id: string) => commit(id));
    expect(await withSource(page, 'old', read)).toBe(page);
    expect(await withSource(page, undefined, read)).toBe(page);
    expect(read).not.toHaveBeenCalled();
  });

  it('includes an older revision or one from a different branch instead of selecting the latest', async () => {
    const read = async (id: string) => commit(id);
    const all = await withSource([commit('main')], 'side', read);
    expect(all.map((row) => row.id)).toEqual(['side', 'main']);
    expect(await withSource([], 'side', read)).toEqual([commit('side')]);
    await expect(withSource([], 'gone', async () => { throw new Error('gone'); })).rejects.toThrow('gone');
  });

  it('only joins above a commit that stays, even after sorting or dropping', () => {
    const keep = { action: 'keep' as const };
    const drop = { action: 'drop' as const };
    const join = { action: 'join' as const };
    const rows = [join, keep, drop];
    const rules = joinRules(rows);
    expect([0, 1, 2].map(rules.canJoin)).toEqual([true, false, false]);
    expect(rules.nothingToJoin).toBe(false);
    expect(joinRules(moveItem(rows, 1, 0)).nothingToJoin).toBe(true);
    expect(joinRules([join, drop, join, keep]).nothingToJoin).toBe(false);
    expect(joinRules([join, drop]).nothingToJoin).toBe(true);
    expect(joinRules([drop, drop]).nothingToJoin).toBe(false);
  });
});
