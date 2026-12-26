import { useEffect } from 'react';
import type { Project } from '../api/types';
import { useFamily } from './trees';

const NAME = 'owo-open-desks';

/** The project whose desks somebody wants to see. Its page may not even be open yet. */
let wanted: string | null = null;

export const wantsDesks = (project: string) => wanted === project;

/** The board shows them. */
export function showsDesks(project: string) {
  if (wantsDesks(project)) wanted = null;
}

/** Another project was opened before the board was there. A later visit has nothing to do with that click. */
export function useOnlyDesksOf(project: string) {
  useEffect(() => {
    if (!wantsDesks(project)) wanted = null;
  }, [project]);
}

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
    wanted = project.id;
    select(open && home(open).id === project.id ? open.id : project.id);
    dispatchEvent(new CustomEvent(NAME, { detail: project.id }));
  };
}
