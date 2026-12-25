import { useEffect } from 'react';
import type { Project } from '../api/types';

const NAME = 'owo-goto-commit';

const waiting = new Map<string, string>();

/** Shows a commit in the history, from wherever the user is. The history may not even be open yet. */
export function goToCommit(project: Project, commit: string) {
  waiting.set(project.id, commit);
  dispatchEvent(new CustomEvent(NAME, { detail: project.id }));
}

export function takeCommit(project: string): string | undefined {
  const found = waiting.get(project);
  waiting.delete(project);
  return found;
}

export function useGoToCommit(project: string, run: () => void) {
  useEffect(() => {
    const listen = (event: Event) => {
      if ((event as CustomEvent<string>).detail === project) run();
    };
    addEventListener(NAME, listen);
    return () => removeEventListener(NAME, listen);
  }, [project, run]);
}
