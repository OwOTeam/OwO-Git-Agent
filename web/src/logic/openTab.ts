import { useEffect } from 'react';
import type { Project } from '../api/types';
import type { BoardPart } from './boardParts';
import type { Tab } from './project';

const NAME = 'owo-open-tab';

interface Wish {
  project: string;
  tab: Tab | 'tasks';
  part?: BoardPart;
}

/** Shows a view of the project that is open, from a window on top of it. */
export const openTab = (project: Project, tab: Wish['tab'], part?: BoardPart) =>
  dispatchEvent(new CustomEvent<Wish>(NAME, { detail: { project: project.id, tab, part } }));

export function useOpenTab(project: string, home: string, show: (tab: Tab, part?: BoardPart) => void) {
  useEffect(() => {
    const listen = (event: Event) => {
      const wish = (event as CustomEvent<Wish>).detail;
      // Older callers used a top-level Tasks view.
      if (wish.tab === 'tasks') {
        if (wish.project === project || wish.project === home) show('board', 'tasks');
      } else if (wish.project === project || (wish.tab === 'board' && wish.project === home)) {
        show(wish.tab, wish.part);
      }
    };
    addEventListener(NAME, listen);
    return () => removeEventListener(NAME, listen);
  }, [project, home, show]);
}
