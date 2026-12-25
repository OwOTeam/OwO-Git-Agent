import { describe, expect, it } from 'vitest';
import type { RulesPreview, RuleWish } from '../src/api/branchRules';
import { branchNames, ruleTable } from '../src/lib/ruleTable';

const t = ((name: string, values?: object) => (values ? `${name} ${JSON.stringify(values)}` : name).replace('rule_change.', '')) as never;
const nothing: RuleWish = { no_force_push: false, no_deletion: false, pull_request: false, approvals: 0, conversations: false, checks: [], signatures: false, no_merge_commits: false };
const table = (before: Partial<RuleWish>, after: Partial<RuleWish>, admins = false) => {
  const side = (wish: Partial<RuleWish>, on: boolean) => ({ wish: { ...nothing, ...wish }, admins: on && admins, on });
  return ruleTable(t, { before: side(before, false), after: side(after, true) } as RulesPreview).map(({ what, before: old, after: fresh, changed }) => [what, old, fresh, changed]);
};

describe('the comparison of rules', () => {
  it('always says what matters every day', () => {
    expect(table({}, { no_force_push: true })).toEqual([
      ['force_push', 'may', 'may_not', true],
      ['delete', 'may', 'may', false],
      ['push', 'may', 'may', false],
    ]);
  });

  it('says the rest if it is demanded on one side', () => {
    const lines = table({ checks: ['a', 'b'], signatures: true }, { pull_request: true, approvals: 2, conversations: true }, true).slice(2);
    expect(lines).toEqual([
      ['push', 'may', 'only_by_pull', true],
      ['approvals', 'not_needed', 'people {"count":2}', true],
      ['conversations', 'not_needed', 'needed', true],
      ['checks', 'a, b', 'not_needed', true],
      ['signatures', 'needed', 'not_needed', true],
      ['admins', '–', 'may', true],
    ]);
  });

  it('names branches in plain words', () => {
    expect(branchNames(t, ['refs/heads/main', 'refs/heads/release/*', '~ALL', '~DEFAULT_BRANCH'])).toBe('main, release/*, all_branches, default_branch');
  });
});
