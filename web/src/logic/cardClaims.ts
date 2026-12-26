import { useState } from 'react';
import { api } from '../api/client';
import type { Card, CardWorker, KnownTalk, Project } from '../api/types';
import { useI18n } from '../i18n';
import { useResource } from '../lib/useResource';
import type { Changes } from './boardOrder';
import { useHeldCard } from './cardRequests';
import { cardTitle, workerName } from './cardWords';
import { handOver } from './handover';
import { useShell } from './shell';

/** More of them are found by typing. */
const MOST_SHOWN = 30;

/** What comes from a conversation belongs to it already, and old ticks are over. */
export const canClaim = (card: Card) => card.origin !== 'talk' && !card.finished.length;

type Work = Pick<CardWorker, 'agent' | 'talk' | 'task' | 'title'> & { model?: string | null };

/** Gives cards to conversations, and takes them back. */
export function useCardClaims(project: Project, { cards, board, change, undo }: Changes) {
  const { t } = useI18n();
  const { notify } = useShell();
  /** The card that a conversation is being picked for. */
  const opened = useHeldCard(board);
  const put = (card: Card, { agent, talk, task }: Work, claimed: boolean) =>
    cards.put(card, '/claim', { agent, talk, task, claimed });
  const set = async (card: Card, work: Work, claimed: boolean) => {
    if (!(await change('claim', () => put(card, work, claimed)))) return false;
    notify({
      tone: 'ok',
      title: t(claimed ? 'board.claimed' : 'board.unclaimed', { title: cardTitle(card, t), who: workerName(work, t) }),
      action: undo(() => put(card, work, !claimed)),
    });
    return true;
  };
  return {
    /** Nothing is typed there, so its window closes when the card is gone. */
    opened: opened.lost ? null : opened,
    open: opened.hold,
    give: (card: Card, talk: KnownTalk) => set(card, { ...talk, task: null }, true),
    takeBack: (card: Card, worker: CardWorker) => set(card, worker, false),
    showTask: (task: string) => handOver(project, { task }),
  };
}

/** The conversations of the project to pick from, the latest first. */
export function useKnownTalks(project: Project) {
  const { t } = useI18n();
  const url = `/projects/${project.id}/board/talks`;
  const all = useResource(url, () => api.get<KnownTalk[]>(url));
  const [typed, setTyped] = useState('');
  const words = typed.toLowerCase().split(/\s+/).filter(Boolean);
  const found = (all.data ?? []).filter((talk) => {
    const name = workerName(talk, t).toLowerCase();
    return words.every((word) => name.includes(word));
  });
  return { all, typed, setTyped, shown: found.slice(0, MOST_SHOWN), left: Math.max(0, found.length - MOST_SHOWN) };
}
