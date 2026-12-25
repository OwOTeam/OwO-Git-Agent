import { describe, expect, it } from 'vitest';
import type { BranchRule, Demand, Obstacle, RulesAfter, Verdict } from '../src/api/branchRules';
import { translate, type Translate } from '../src/i18n';
import de from '../src/i18n/de.json';
import en from '../src/i18n/en.json';
import zh from '../src/i18n/zh-CN.json';
import { bySource, commonException, laterPush, ruleWords } from '../src/lib/ruleWords';

const t: Translate = (key, values) => translate('en', key, values);

const PLAIN = [
  'no_force_push', 'no_deletion', 'no_creation', 'no_update', 'chosen_people', 'locked', 'no_merge_commits', 'signatures',
  'conversations', 'merge_queue', 'quality', 'coverage', 'licenses', 'copilot_review',
] as const;
const pattern = (how: string, not: boolean) => ({ kind: 'pattern', of: 'message', how, text: 'feat', not }) as Demand;
const RULES: Demand[] = [
  ...PLAIN.map((kind) => ({ kind })),
  { kind: 'pull_request', approvals: 2, code_owners: true, last_push: true, again: true, more: true },
  { kind: 'pull_request', approvals: 0, code_owners: false, last_push: false, again: false, more: false },
  { kind: 'merge_ways', ways: ['squash', 'rebase'] },
  { kind: 'checks', names: ['build', 'test'], up_to_date: true, not_for_new: true },
  { kind: 'checks', names: [], up_to_date: false, not_for_new: false },
  { kind: 'deployments', places: ['test'] },
  { kind: 'workflows', files: ['a.yml'] },
  { kind: 'scans', tools: ['CodeQL'] },
  ...['starts_with', 'ends_with', 'contains', 'regex'].flatMap((how) => [pattern(how, false), pattern(how, true)]),
  { kind: 'paths', list: ['secret/'] },
  { kind: 'extensions', list: ['.exe'] },
  { kind: 'path_length', most: 200 },
  { kind: 'file_size', most: 5 },
  { kind: 'unknown', name: 'future_rule' },
];

describe('the words for a rule', () => {
  it('exist for every rule in every language', () => {
    for (const texts of [en, zh, de] as Record<string, string>[]) {
      for (const rule of RULES) {
        const say: Translate = (key, values) => {
          expect(texts, key).toHaveProperty([key]);
          return translate('en', key, values);
        };
        const { text, more } = ruleWords(say, rule);
        // Every gap is filled.
        for (const line of [text, ...more]) expect(line).not.toMatch(/\{\{|branch_rule\./);
      }
    }
  });

  it('name what matters', () => {
    const say = (rule: Demand) => ruleWords(t, rule).text;
    expect(say(RULES.find((rule) => rule.kind === 'pull_request')!)).toContain('2 people');
    expect(say(RULES.find((rule) => rule.kind === 'checks')!)).toContain('build, test');
    expect(say({ kind: 'unknown', name: 'future_rule' })).toContain('future_rule');
    expect(ruleWords(t, RULES.find((rule) => rule.kind === 'pull_request')!).more).toHaveLength(4);
  });

  it('say an exception once if it is the same for all', () => {
    const rule = (exception: string) => ({ kind: 'locked', exception }) as BranchRule;
    expect(commonException([rule('always'), rule('always')])).toBe('always');
    expect(commonException([rule('always'), rule('unknown')])).toBeNull();
  });
});

const obstacle = (verdict: Verdict, kind: 'locked' | 'no_merge_commits' | 'signatures', set = 'Keep main'): Obstacle => ({
  verdict, rule: { kind, exception: 'never' }, origin: 'repository', owner: '', set, page: '',
});

describe('rules in the way', () => {
  it('stay with the ruleset they are from', () => {
    const [one, other, again] = [obstacle('blocked', 'locked'), obstacle('blocked', 'signatures', 'Club'), obstacle('blocked', 'signatures')];
    expect(bySource([one, other, again])).toEqual([[one, again], [other]]);
  });

  const after = (rest: Partial<RulesAfter>): RulesAfter => ({ branch: 'main', told: 'all', merge: [], rebase: [], ...rest });
  const nothing = { both: [], merge: [], rebase: [], unknown: null };

  it('help to choose between merge and rebase only if they differ', () => {
    const merges = obstacle('blocked', 'no_merge_commits');
    const found = laterPush(t, after({ merge: [merges] }), true);
    expect(found).toEqual({ ...nothing, merge: ['GitHub will stop the push of main afterwards: No merge commits'] });
    const locked = [obstacle('blocked', 'locked'), obstacle('maybe', 'signatures')];
    const same = laterPush(t, after({ merge: locked, rebase: locked }), true);
    expect([same.both.length, same.merge, same.rebase]).toEqual([2, [], []]);
    // A fast-forward leaves nothing to choose.
    expect(laterPush(t, after({ merge: [merges] }), false).both).toHaveLength(1);
  });

  it('are not mentioned if nothing will be stopped, unless nobody knows', () => {
    expect(laterPush(t, null, true)).toEqual(nothing);
    expect(laterPush(t, after({ merge: [obstacle('excepted', 'locked')] }), true)).toEqual(nothing);
    expect(laterPush(t, after({ told: 'nothing' }), true).unknown).toContain('main');
    expect(laterPush(t, after({ told: 'part' }), true).unknown).toContain('main');
  });
});
