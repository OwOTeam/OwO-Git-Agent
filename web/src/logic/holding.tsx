import { useEffect, useRef } from 'react';
import { api } from '../api/client';
import type { Missed } from '../api/follow';
import { useI18n } from '../i18n';
import { useResource } from '../lib/useResource';
import { isCovered } from '../lib/windows';
import { useFollow } from './follow';
import { useGuide } from './guide';
import { useAction, useShell } from './shell';
import { useTools } from './tools';

/** In which projects agents outside wait for the user before they change something with Git. */
export function useHolding() {
  const { t } = useI18n();
  const { confirm } = useShell();
  const { isFollowed: isHeld, follow: hold, ...state } = useFollow('hold');
  return {
    ...state,
    isHeld,
    /** Before it is switched on, the user hears what waiting means. */
    hold: async (project: { id: string; name: string }, on: boolean) => {
      const question = {
        title: t('hold.ask', { project: project.name }),
        lines: [t('hold.ask_wait'), t('hold.ask_closed'), t('hold.limits')],
        confirm: t('hold.ask_go'),
        easy: true,
      };
      if (on && !(await confirm(question))) return false;
      return hold(project.id, on);
    },
  };
}

/** Once, after the program was opened: what agents have changed meanwhile without a question. */
export function MissedOffer() {
  const { open } = useTools();
  const { page } = useGuide();
  const isShown = useRef(false);
  const { data } = useResource('missed', () => api.get<Missed[]>('/agents/missed'));
  useEffect(() => {
    if (!data?.length || page !== null || isShown.current) return;
    // Never on top of something else.
    const show = () => {
      if (isCovered()) return;
      clearInterval(timer);
      isShown.current = true;
      open({ kind: 'missed', all: data });
    };
    const timer = setInterval(show, 400);
    show();
    return () => clearInterval(timer);
  }, [data, page]);
  return null;
}

/** What came after these stays for the next time. */
export function useSeen(all: Missed[], close: () => void) {
  const { busy, run } = useAction();
  return {
    busy: busy !== null,
    see: async () => {
      const until = Math.max(...all.map(({ seconds }) => seconds));
      if (await run('seen', () => api.post('/agents/missed/seen', { until }))) close();
    },
  };
}
