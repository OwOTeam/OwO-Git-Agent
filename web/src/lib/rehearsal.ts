import type { HistoryPicture, Rehearsal } from '../api/types';

/** What becomes of the commits between two pictures. */
export interface Outcome {
  /** Commits that did not exist before, without new versions of others. */
  added: string[];
  /** Commits that got a new version somewhere else, by the id of the old one. */
  moved: string[];
  /** Commits no branch leads to any more. */
  gone: string[];
  /** The latest stash is not in the list any more. */
  unstashed: boolean;
}

export function outcome({ before, after }: Rehearsal, stashAction?: 'stash' | 'unstash'): Outcome {
  const old = new Set(before.dots.map((dot) => dot.id));
  const now = new Set(after.dots.map((dot) => dot.id));
  const stash = before.pointers.find(({ name }) => name === 'refs/stash')?.commit;
  const versions = after.dots.flatMap((dot) => (dot.from && !now.has(dot.from) ? [dot.from] : []));
  return {
    // Those that were only out of sight are not new: they have no "from" and
    // another branch already led to them.
    added: after.dots.filter((dot) => !old.has(dot.id) && !versions.includes(dot.from ?? '')).map((dot) => dot.id),
    moved: versions,
    gone: before.dots
      .filter((dot) => !now.has(dot.id) && !versions.includes(dot.id) && dot.id !== stash)
      .map((dot) => dot.id),
    // The picture only shows the newest stash. Pushing hides the previous tip, popping can expose it again.
    unstashed: stash !== undefined && !now.has(stash) &&
      (stashAction === 'unstash' || (!stashAction && !after.pointers.some(({ name }) => name === 'refs/stash'))),
  };
}

/** Commits out of `gone` that no branch here has led to. For those, nothing is kept. */
export function onlyRemote({ before }: Rehearsal, gone: string[]): string[] {
  const parents = new Map(before.dots.map((dot) => [dot.id, dot.parents]));
  const next = before.pointers.filter(({ name }) => name.startsWith('refs/heads/')).map(({ commit }) => commit);
  const here = new Set<string>();
  while (next.length) {
    const id = next.pop()!;
    if (here.has(id)) continue;
    here.add(id);
    next.push(...(parents.get(id) ?? []));
  }
  return gone.filter((id) => !here.has(id));
}

/** How many files there are. Previews of older versions have only the list. */
export const total = (count: number, files: unknown[]) => Math.max(count, files.length);

/**
 * The name under which a commit is followed from one picture to the other. A
 * new version takes the name of the old one, unless both are there.
 */
export function dotKeys(picture: HistoryPicture): Map<string, string> {
  const here = new Set(picture.dots.map((dot) => dot.id));
  return new Map(picture.dots.map((dot) => [dot.id, dot.from && !here.has(dot.from) ? dot.from : dot.id]));
}

export interface Name {
  kind: 'branch' | 'remote' | 'tag' | 'stash';
  name: string;
  commit: string;
  current: boolean;
}

/** `refs/heads/main` as people call it. Names that only repeat another are left out. */
export function readNames(picture: HistoryPicture): Name[] {
  return picture.pointers.flatMap(({ name, commit }): Name[] => {
    if (name === 'refs/stash') return [{ kind: 'stash', name: 'stash', commit, current: false }];
    if (name.endsWith('/HEAD')) return [];
    const found = /^refs\/(heads|remotes|tags)\/(.+)$/.exec(name);
    if (!found) return [];
    const kind = ({ heads: 'branch', remotes: 'remote', tags: 'tag' } as const)[found[1] as 'heads'];
    return [{ kind, name: found[2]!, commit, current: kind === 'branch' && found[2] === picture.branch }];
  });
}

/** Whether there is anything to see. */
export const isStill = ({ before, after }: Rehearsal) => JSON.stringify(before) === JSON.stringify(after);
