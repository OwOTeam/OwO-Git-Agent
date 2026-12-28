import type { Plan, PlanWindow, Program } from '../api/types';
import type { Translate } from '../i18n';

export function periodName(t: Translate, { minutes }: PlanWindow) {
  const hours = (minutes ?? 0) / 60;
  const days = hours / 24;
  return !minutes ? '' : days >= 28 ? t('plan.month') : days === 7 ? t('plan.week') : days >= 1 ? t('plan.days', { count: Math.round(days) }) : t('plan.hours', { count: Math.round(hours) });
}

/**
 * Limits of which little or nothing is left: once for each period, and again
 * when it gets worse. `before` says what was told, and `now` is to be kept.
 */
export function planNews(plans: Plan[], before: Record<string, string>) {
  const now: Record<string, string> = {};
  const news: { plan: Plan; window: PlanWindow }[] = [];
  for (const plan of plans) {
    for (const window of plan.watched ? plan.windows : []) {
      if (window.level === 'ok') continue;
      const key = `${plan.agent} ${window.minutes} ${window.scope ?? ''}`;
      if (window.level === 'low' && window.pace.mood === 'short') {
        // The alarm says the same and more. What was told before stays told.
        if (before[key]) now[key] = before[key];
        continue;
      }
      now[key] = `${window.level} ${window.resets_at?.slice(0, 13)}`;
      if (before[key] !== now[key] && !reserveSaysIt(plan, window)) news.push({ plan, window });
    }
  }
  return { now, news };
}

/** No second message about the same limit when the reserve is reached. */
export const reserveSaysIt = (plan: Plan, window: PlanWindow) =>
  window.scope === null && plan.reserve?.minutes === window.minutes;

// `max` is from Claude Code, which does not say whether it is the one with five or twenty times as much.
const NAMES: Record<string, string> = { max: 'Max', go: 'Go', plus: 'Plus', pro: 'Pro', prolite: 'Pro Lite', promax: 'Pro Max', team: 'Team' };
const GROUPS: [RegExp, string][] = [
  [/business/, 'Business'],
  [/^ent/, 'Enterprise'],
  [/^edu/, 'Edu'],
];

/** An amount in the smallest unit of a currency, such as cents, in the usual one. Null if there is no such currency. */
export function minorUnits(amount: number, currency: string): number | null {
  // Three letters are all that is needed. Anything else would be an error.
  if (!/^[a-z]{3}$/i.test(currency)) return null;
  const { maximumFractionDigits } = new Intl.NumberFormat('en', { style: 'currency', currency }).resolvedOptions();
  return amount / 10 ** (maximumFractionDigits ?? 2);
}

/** The name of a subscription, from the word the agent has for it. `free` is left to be translated, and `null` says nothing. */
export function planKind(word: string | null, agent?: Program): string | null {
  if (!word || word === 'free') return word || null;
  if (agent === 'antigravity') return /^Google AI (Pro|Ultra|Plus)$/.exec(word)?.[1] ?? word;
  return NAMES[word] ?? GROUPS.find(([pattern]) => pattern.test(word))?.[1] ?? null;
}
