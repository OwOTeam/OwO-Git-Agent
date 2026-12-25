import type { BranchRule, Demand, Obstacle, RuleException, RulesAfter } from '../api/branchRules';
import type { Translate } from '../i18n';
import { sameContent } from './useResource';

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
    case 'reviews': {
      const lines = [
        rule.changes && say('review_changes'),
        rule.approvals > 0 && say('review_approvals', { count: rule.approvals }),
        rule.code_owners && say('review_code_owners'),
        rule.last_push && say('review_last_push'),
      ].filter((line) => line !== false);
      return { text: lines[0] ?? '', more: lines.slice(1) };
    }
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

/** Rules of one ruleset together, so that its name is there only once. */
export function bySource(obstacles: Obstacle[]): Obstacle[][] {
  const groups = new Map<string, Obstacle[]>();
  for (const obstacle of obstacles) {
    const { origin, owner, set, page } = obstacle;
    const key = JSON.stringify([origin, owner, set, page]);
    groups.set(key, [...(groups.get(key) ?? []), obstacle]);
  }
  return [...groups.values()];
}

/** What the push after a merge or rebase will meet. Each line is a sentence. */
export interface Later {
  /** The same whichever way is taken, so it does not help to choose. */
  both: string[];
  merge: string[];
  rebase: string[];
  /** What is not known, or not yet. */
  unknown: string | null;
}

interface Answer {
  /** Null if the push does not go to GitHub. */
  data: RulesAfter | null | undefined;
  failed: boolean;
  /** It takes longer than a moment. */
  slow: boolean;
}

/** `diverged`: there are two ways to choose from. `branch` is the one in use. */
export function laterPush(t: Translate, { data, failed, slow }: Answer, branch: string, diverged: boolean): Later {
  const nothing: Later = { both: [], merge: [], rebase: [], unknown: null };
  // Silence would look as if there were no rules.
  if (failed) return { ...nothing, unknown: t('rule_ahead.later_unknown', { branch }) };
  if (slow) return { ...nothing, unknown: t('rule_ahead.asking') };
  if (!data) return nothing;
  if (data.told === 'nothing') return { ...nothing, unknown: t('rule_ahead.later_unknown', { branch: data.branch }) };
  // Whoever is excepted gets through, so there is nothing to say.
  const lines = (obstacles: Obstacle[]) =>
    (['blocked', 'maybe'] as const).flatMap((verdict) => {
      const found = obstacles.filter((obstacle) => obstacle.verdict === verdict);
      const words = [...new Set(found.map(({ rule }) => ruleWords(t, rule).text))];
      return words.length ? [t(`rule_ahead.later_${verdict}`, { branch: data.branch, rules: words.join(t('branch_rule.between')) })] : [];
    });
  const [merge, rebase] = [lines(data.merge), lines(data.rebase)];
  const unknown = data.told === 'part' ? t('rule_ahead.part') : null;
  if (!diverged || sameContent(merge, rebase)) return { ...nothing, both: merge, unknown };
  return { ...nothing, merge, rebase, unknown };
}
