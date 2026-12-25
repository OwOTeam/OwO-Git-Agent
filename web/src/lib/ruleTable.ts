import type { RulesPreview, RuleStanding } from '../api/branchRules';
import type { Translate } from '../i18n';

export interface RuleLine {
  what: string;
  before: string;
  after: string;
  changed: boolean;
}

const plain = (pattern: string) => pattern.replace(/^refs\/heads\//, '');

/** Which branches a ruleset is for. */
export const branchNames = (t: Translate, patterns: string[]) =>
  patterns
    .map((pattern) =>
      pattern === '~ALL' ? t('rule_change.all_branches') : pattern === '~DEFAULT_BRANCH' ? t('rule_change.default_branch') : plain(pattern),
    )
    .join(', ');

/** What anybody can do with the branch, now and afterwards. What matters every day is always said, the rest only if it is demanded. */
export function ruleTable(t: Translate, { before, after }: RulesPreview): RuleLine[] {
  const say = (name: string, values?: Record<string, string | number>) => t(`rule_change.${name}`, values);
  const may = (forbidden: boolean) => say(forbidden ? 'may_not' : 'may');
  const line = (what: string, tell: (side: RuleStanding) => string, always = true, matters = (_: RuleStanding) => false): RuleLine | null => {
    const [old, fresh] = [tell(before), tell(after)];
    return always || matters(before) || matters(after) ? { what: say(what), before: old, after: fresh, changed: old !== fresh } : null;
  };
  const lines = [
    line('force_push', ({ wish }) => may(wish.no_force_push)),
    line('delete', ({ wish }) => may(wish.no_deletion)),
    line('push', ({ wish }) => (wish.pull_request ? say('only_by_pull') : say('may'))),
    line('approvals', ({ wish }) => (wish.approvals ? say('people', { count: wish.approvals }) : say('not_needed')), false, ({ wish }) => wish.pull_request),
    line('conversations', ({ wish }) => say(wish.conversations ? 'needed' : 'not_needed'), false, ({ wish }) => wish.conversations),
    line('checks', ({ wish }) => wish.checks.join(', ') || say('not_needed'), false, ({ wish }) => wish.checks.length > 0),
    line('signatures', ({ wish }) => say(wish.signatures ? 'needed' : 'not_needed'), false, ({ wish }) => wish.signatures),
    line('merge_commits', ({ wish }) => may(wish.no_merge_commits), false, ({ wish }) => wish.no_merge_commits),
    // Without the ruleset, there is nothing to be an exception from.
    line('admins', ({ on, admins }) => (on ? may(!admins) : '–'), false, ({ on, admins }) => on && admins),
  ];
  return lines.filter((one) => one !== null);
}
