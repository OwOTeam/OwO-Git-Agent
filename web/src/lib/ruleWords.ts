import type { BranchRule, Demand, RuleException } from '../api/branchRules';
import type { Translate } from '../i18n';

const many = (names: string[]) => names.join(', ');

/** What a rule says, and what else belongs to it. Names come from GitHub and are only shown as text. */
export function ruleWords(t: Translate, rule: Demand): { text: string; more: string[] } {
  const say = (name: string, values?: Record<string, string | number>) => t(`branch_rule.${name}`, values);
  const one = (text: string, ...more: (string | false)[]) => ({ text, more: more.filter((line) => line !== false) });
  switch (rule.kind) {
    case 'pull_request':
      return one(
        rule.approvals ? say('pull_request', { count: rule.approvals }) : say('pull_request_alone'),
        rule.code_owners && say('code_owners'),
        rule.last_push && say('last_push'),
        rule.again && say('again'),
        rule.more && say('more_options'),
      );
    case 'merge_ways':
      return one(say('merge_ways', { ways: many(rule.ways.map((way) => t(`pull.method_${way}`))) }));
    case 'checks':
      return one(
        rule.names.length ? say('checks', { names: many(rule.names) }) : say('checks_any'),
        rule.up_to_date && say('up_to_date'),
        rule.not_for_new && say('not_for_new'),
      );
    case 'deployments':
      return one(say('deployments', { places: many(rule.places) }));
    case 'workflows':
      return one(say('workflows', { files: many(rule.files) }));
    case 'scans':
      return one(say('scans', { tools: many(rule.tools) }));
    case 'pattern':
      return one(say(`pattern_${rule.not ? 'not_' : ''}${rule.how}`, { what: say(`of_${rule.of}`), text: rule.text }));
    case 'paths':
    case 'extensions':
      return one(say(rule.kind, { list: many(rule.list) }));
    case 'path_length':
    case 'file_size':
      return one(say(rule.kind, { count: rule.most }));
    case 'unknown':
      return one(say('unknown', { name: rule.name }));
    default:
      return one(say(rule.kind));
  }
}

/** The exception that all rules have in common, or null if they differ. */
export function commonException(rules: BranchRule[]): RuleException | null {
  const first = rules[0]?.exception ?? null;
  return rules.every((rule) => rule.exception === first) ? first : null;
}
