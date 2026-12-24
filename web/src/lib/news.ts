import type { Run, Summary } from '../api/types';

/** Projects that need a person. */
export const waitingFor = (summaries: Summary[]) =>
  summaries.filter((item) => !item.error && (item.behind > 0 || item.conflicts > 0 || item.leaks.urgent > 0)).length;

/** Projects with more to pull than when one looked before. */
export function freshCommits(before: ReadonlyMap<string, number> | null, summaries: Summary[]) {
  // The first look only tells how things are.
  if (!before) return [];
  return summaries.flatMap(({ id, behind }) => {
    const more = behind - (before.get(id) ?? behind);
    return more > 0 ? [{ id, count: behind }] : [];
  });
}

/** Runs that failed while one was watching. Old failures are no news. */
export function freshFailures(unfinished: ReadonlySet<number>, runs: Run[]) {
  return runs.filter((run) => unfinished.has(run.id) && run.state === 'failed');
}
