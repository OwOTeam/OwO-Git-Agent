import { useEffect } from 'react';
import type { Project } from '../api/types';
import type { Tab } from './project';

const NAME = 'owo-open-tab';

interface Wish {
  project: string;
  tab: Tab;
}

/** Shows a view of the project that is open, from a window on top of it. */
export const openTab = (project: Project, tab: Tab) =>
  dispatchEvent(new CustomEvent<Wish>(NAME, { detail: { project: project.id, tab } }));

export function useOpenTab(project: string, show: (tab: Tab) => void) {
  useEffect(() => {
    const listen = (event: Event) => {
      const wish = (event as CustomEvent<Wish>).detail;
      if (wish.project === project) show(wish.tab);
    };
    addEventListener(NAME, listen);
    return () => removeEventListener(NAME, listen);
  }, [project, show]);
}
