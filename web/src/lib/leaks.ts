import type { Leak } from '../api/leaks';

export type LeakGroup = 'urgent' | 'local' | 'ask' | 'done';

/** What has to be done about it. */
export function groupOf({ answer, certain, reach }: Leak): LeakGroup {
  if (answer === 'replaced' || answer === 'not_secret') return 'done';
  if (!certain) return 'ask';
  return reach === 'local' ? 'local' : 'urgent';
}

/** In the order in which they are dealt with, without the empty ones. */
export function inGroups(leaks: Leak[]): { group: LeakGroup; leaks: Leak[] }[] {
  const all = (['urgent', 'local', 'ask', 'done'] as const).map((group) => ({
    group,
    leaks: leaks.filter((leak) => groupOf(leak) === group),
  }));
  return all.filter(({ leaks: some }) => some.length > 0);
}
