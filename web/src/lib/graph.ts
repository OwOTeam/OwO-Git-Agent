import type { Commit } from '../api/types';

/** Lines and the dot of one row in the history graph. Columns count from 0. */
export interface GraphRow {
  column: number;
  /** Lines from the top edge to the bottom edge. */
  passing: [from: number, to: number][];
  /** Lines from the top edge to the dot. */
  incoming: number[];
  /** Lines from the dot to the bottom edge. */
  outgoing: number[];
  width: number;
}

/**
 * Assigns a column to every commit. `lanes` holds, for each column, the commit
 * the line in it leads to. Commits must come before their parents.
 */
export function layoutGraph(commits: Pick<Commit, 'id' | 'parents'>[]): GraphRow[] {
  let lanes: (string | null)[] = [];
  return commits.map((commit) => {
    const before = lanes;
    const incoming = before.flatMap((id, column) => (id === commit.id ? [column] : []));
    const free = before.indexOf(null);
    const column = incoming[0] ?? (free === -1 ? before.length : free);

    const after = before.map((id) => (id === commit.id ? null : id));
    const outgoing = commit.parents.map((parent, index) => {
      const known = after.indexOf(parent);
      if (known !== -1) return known;
      const empty = index === 0 ? column : after.findIndex((id, at) => id === null && at !== column);
      const target = empty === -1 ? Math.max(after.length, column + 1) : empty;
      after[target] = parent;
      return target;
    });
    for (let at = 0; at < after.length; at++) after[at] ??= null;
    while (after.at(-1) === null) after.pop();
    lanes = after;

    const passing = before.flatMap((id, at): [number, number][] =>
      id !== null && id !== commit.id ? [[at, at]] : [],
    );
    return {
      column,
      passing,
      incoming,
      outgoing,
      width: Math.max(before.length, after.length, column + 1),
    };
  });
}
