import { useEffect } from 'react';
import type { Project } from '../api/types';
import { useFamily } from './trees';

const NAME = 'owo-open-desks';

/** The project whose desks somebody wants to see. Its page may not even be open yet. */
interface Visit {
  project: string;
  /** A tray visit opens the given desk, or returns to the live room with none open. */
  desk?: string | null;
}
let wanted: Visit | null = null;

export const wantsDesks = (project: string) => wanted?.project === project;
export const requestedDesk = (project: string) => wanted?.project === project ? wanted.desk : undefined;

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

export function useOpenDesks(project: string, run: (desk?: string | null) => void) {
  useEffect(() => {
    const listen = (event: Event) => {
      const visit = (event as CustomEvent<Visit>).detail;
      if (visit.project === project) run(visit.desk);
    };
    addEventListener(NAME, listen);
    return () => removeEventListener(NAME, listen);
  }, [project, run]);
}

/** From the list of projects to the desks of one. If one of its further folders is open, that stays. */
export function useToDesks(select: (id: string) => void) {
  const { home, open } = useFamily();
  return (project: Project, desk?: string | null) => {
    wanted = { project: project.id, desk };
    select(open && home(open).id === project.id ? open.id : project.id);
    dispatchEvent(new CustomEvent(NAME, { detail: wanted }));
  };
}
