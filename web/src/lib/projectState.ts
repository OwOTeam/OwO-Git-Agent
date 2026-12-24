import type { Summary } from '../api/types';

export type StateName = 'leaks' | 'conflicts' | 'staged' | 'modified' | 'untracked' | 'ahead' | 'behind' | 'unpublished';

export interface ProjectState {
  name: StateName;
  /** `null` for a state that has no number. */
  count: number | null;
}

/** What waits in a project, in the order in which it is dealt with. */
export function projectStates(summary: Summary): ProjectState[] {
  if (summary.error) return [];
  const counts = { ...summary, leaks: summary.leaks.urgent };
  const counted = (['leaks', 'conflicts', 'staged', 'modified', 'untracked', 'ahead', 'behind'] as const)
    .map((name) => ({ name, count: counts[name] }))
    .filter((state) => state.count > 0);
  return summary.unpublished ? [...counted, { name: 'unpublished', count: null }] : counted;
}
