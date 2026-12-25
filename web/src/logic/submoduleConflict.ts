import { useEffect } from 'react';
import type { SubmoduleSides, Walk } from '../api/submodules';
import type { Project } from '../api/types';
import { useWalk } from './submodules';

/** The submodule can be changed in its own window or in a terminal meanwhile. */
const AGAIN = 10_000;

/** Whether everything in the first commit is also in the second one. */
const contains = (walk: Walk | undefined) => walk?.standing.is === 'newer' || walk?.standing.is === 'same';

/** Compares the commits of both sides, and the one that is open now if it is another one. */
export function useSubmoduleConflict(project: Project, path: string, sides: SubmoduleSides, reload: () => Promise<void>) {
  const { ours, theirs, open } = sides;
  useEffect(() => {
    const again = () => {
      if (document.visibilityState === 'visible') void reload();
    };
    const timer = setInterval(again, AGAIN);
    window.addEventListener('focus', again);
    return () => {
      clearInterval(timer);
      window.removeEventListener('focus', again);
    };
  }, [reload]);
  const third = open !== null && open !== ours && open !== theirs ? open : null;
  const between = useWalk(project, { path, from: ours, to: theirs });
  const fromOurs = useWalk(project, { path, from: ours, to: third });
  const fromTheirs = useWalk(project, { path, from: theirs, to: third });
  return {
    between: between.data,
    comparing: between.loading,
    /** Neither of the two sides, for example a merge of both. */
    third,
    /** Nothing gets lost with it. */
    complete: contains(fromOurs.data) && contains(fromTheirs.data),
  };
}
