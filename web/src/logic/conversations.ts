import { useRef, useState } from 'react';
import { api } from '../api/client';
import type { Project, WorkActor, WorkPage, WorkView } from '../api/types';
import { useI18n, type Translate } from '../i18n';
import { byAgent, cardsOf, childrenOf, featuresOf, isHelper, isSame, type ActorId } from '../lib/actors';
import { modelName } from '../lib/modelName';
import { sameContent, useResource } from '../lib/useResource';
import type { BoardState } from './board';
import { talkName } from './cardWords';

/** A new look at who is at work. Only files that changed are read again. */
const FRESH = 10_000;
const SHOWN = 'owo-board-part:';

export const PARTS = ['cards', 'talks'] as const;
export type BoardPart = (typeof PARTS)[number];

/** Whether the board shows its cards or the conversations behind them, and which one is open. */
export function useBoardParts(project: Project) {
  const [part, setPart] = useState<BoardPart>(() => (localStorage.getItem(SHOWN + project.id) === 'talks' ? 'talks' : 'cards'));
  const [opened, open] = useState<ActorId | null>(null);
  const show = (next: BoardPart) => {
    localStorage.setItem(SHOWN + project.id, next);
    setPart(next);
  };
  return {
    part,
    show,
    opened,
    open,
    /** From a card to a conversation behind it. The next visit begins where the user chose to. */
    visit: (id: ActorId) => {
      setPart('talks');
      open(id);
    },
  };
}

/** Everybody who worked in the project lately. */
export function useConversations(project: Project, state: BoardState) {
  const [all, setAll] = useState(false);
  const url = `/projects/${project.id}/board/work`;
  const found = useResource(`${url} ${all} ${state.sources.read.join()}`, () => api.get<WorkView>(url, { all }), FRESH, sameContent);
  // The list stays while the older ones are read.
  const last = useRef<WorkView | undefined>(undefined);
  if (found.data) last.current = found.data;
  const view = found.data ?? last.current;
  const actors = view?.actors ?? [];
  const cards = state.board?.cards ?? [];
  return {
    found,
    view,
    groups: byAgent(actors),
    all,
    showAll: () => setAll(true),
    named: (id: ActorId) => actors.find((actor) => isSame(actor, id)),
    children: (id: ActorId) => childrenOf(actors, id),
    helpers: (id: ActorId) => childrenOf(actors, id).filter(isHelper).length,
    cards: (id: ActorId) => cardsOf(cards, id),
    features: (id: ActorId) => featuresOf(cardsOf(cards, id)),
  };
}

export type Conversations = ReturnType<typeof useConversations>;

/** One of them in detail. What it did, one thing after the other, is not shown yet. */
export function useConversation(project: Project, { agent, id }: ActorId) {
  const url = `/projects/${project.id}/board/work/${agent}/${encodeURIComponent(id)}`;
  return useResource(url, () => api.get<WorkPage>(url, { limit: 1 }), FRESH, sameContent);
}

/** The quiet line below its name: what is known, and nothing else. */
export function useActorLine() {
  const { t, ago } = useI18n();
  return (actor: WorkActor, helpers = 0) => {
    const { files, steps } = actor.totals;
    return [
      actor.model && modelName(actor.model),
      steps && t('talks.steps', { done: steps[0], all: steps[1] }),
      files.length > 0 && t('talks.files', { count: files.length }),
      helpers > 0 && t('talks.helpers', { count: helpers }),
      t('talks.active', { ago: ago(actor.active_at) }),
    ]
      .filter(Boolean)
      .join(' · ');
  };
}

/** How it came to be, for example `Started by “Plan”`. */
export function originOf(actor: WorkActor, parent: WorkActor | undefined, t: Translate): string | null {
  if (!actor.parent) return null;
  // One in the trash, or without news for a week, is not in the list.
  if (!parent) return t(`talks.by_${actor.parent.how}_unknown`);
  return t(`talks.by_${actor.parent.how}`, { title: talkName(parent, t) });
}
