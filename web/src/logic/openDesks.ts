import { useEffect } from 'react';
import type { Project } from '../api/types';
import { useFamily } from './trees';

const NAME = 'owo-open-desks';

/** Projects whose desks somebody wants to see. Their page may not even be open yet. */
const waiting = new Set<string>();

export const wantsDesks = (project: string) => waiting.has(project);

/** The board shows them. */
export const showsDesks = (project: string) => void waiting.delete(project);

export function useOpenDesks(project: string, run: () => void) {
  useEffect(() => {
    const listen = (event: Event) => {
      if ((event as CustomEvent<string>).detail === project) run();
    };
    addEventListener(NAME, listen);
    return () => removeEventListener(NAME, listen);
  }, [project, run]);
}

/** From the list of projects to the desks of one. If one of its further folders is open, that stays. */
export function useToDesks(select: (id: string) => void) {
  const { home, open } = useFamily();
  return (project: Project) => {
    waiting.add(project.id);
    select(open && home(open).id === project.id ? open.id : project.id);
    dispatchEvent(new CustomEvent(NAME, { detail: project.id }));
  };
}
