import type { Plan, PlanWindow } from '../api/types';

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
      if (before[key] !== now[key]) news.push({ plan, window });
    }
  }
  return { now, news };
}

const NAMES: Record<string, string> = { go: 'Go', plus: 'Plus', pro: 'Pro', prolite: 'Pro Lite', promax: 'Pro Max', team: 'Team' };
const GROUPS: [RegExp, string][] = [
  [/business/, 'Business'],
  [/^ent/, 'Enterprise'],
  [/^edu/, 'Edu'],
];

/** The name of a subscription, from the word Codex has for it. `free` is left to be translated, and `null` says nothing. */
export function planKind(word: string | null): string | null {
  if (!word || word === 'free') return word || null;
  return NAMES[word] ?? GROUPS.find(([pattern]) => pattern.test(word))?.[1] ?? null;
}
