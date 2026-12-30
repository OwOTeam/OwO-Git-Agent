import { useCallback, useState } from 'react';
import type { ActorId } from '../lib/actors';
import { requestedDesk, showsDesks, wantsDesks } from './openDesks';
import { wantsHandover } from './handover';

const SHOWN = 'owo-board-part:';

export const PARTS = ['cards', 'tasks', 'talks', 'desks'] as const;
export type BoardPart = (typeof PARTS)[number];

const remembered = (project: string) =>
  PARTS.find((part) => part === localStorage.getItem(SHOWN + project)) ?? 'cards';

/** A visit from elsewhere does not change where the user usually starts. */
export function useBoardParts(project: string) {
  const [part, setPart] = useState<BoardPart>(() =>
    wantsHandover(project) ? 'tasks' : wantsDesks(project) ? 'desks' : remembered(project),
  );
  const [requested, request] = useState(() => ({ desk: requestedDesk(project) }));
  const [opened, open] = useState<ActorId | null>(null);
  const bring = useCallback((next: BoardPart, desk?: string | null) => {
    request({ desk });
    setPart(next);
    if (next === 'desks') showsDesks(project);
  }, [project]);
  const reset = useCallback(() => {
    bring(remembered(project));
    open(null);
  }, [bring, project]);
  return {
    part, requested, opened, open, bring, reset,
    show: (next: BoardPart) => {
      localStorage.setItem(SHOWN + project, next);
      bring(next);
    },
    visit: (id: ActorId) => {
      bring('talks');
      open(id);
    },
  };
}

export type BoardParts = ReturnType<typeof useBoardParts>;
