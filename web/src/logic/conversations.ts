import { useCallback, useEffect, useRef, useState } from 'react';
import { api } from '../api/client';
import type { Agent, Card, Project, WorkActor, WorkPage, WorkView } from '../api/types';
import { useI18n, type Translate } from '../i18n';
import { branchesOf, byAgent, cardsOf, featuresOf, goesBy, helpersOf, runningBehind, type ActorId } from '../lib/actors';
import { drawnOf } from '../lib/bonds';
import { modelName } from '../lib/modelName';
import { sameContent, useResource } from '../lib/useResource';
import type { BoardState } from './board';
import { tiesOf } from './bonds';
import { talkName } from './cardWords';
import { requestedDesk, showsDesks, useOpenDesks, wantsDesks } from './openDesks';
import { useTalkArchive } from './talkArchive';

/** A new look at who is at work. Only files that changed are read again. */
const FRESH = 10_000;
/** The cards only say how much runs, and are open all day. */
const FRESH_CARDS = 30_000;
const SHOWN = 'owo-board-part:';

const ENDS = ['running', 'done', 'failed', 'stopped', 'unclear'] as const;

const WAY = 'owo-board-talks';
/** Narrower than this, a map and the times are mostly beside the window. */
const WIDE = '(min-width: 860px)';

export const WAYS = ['list', 'tiles', 'map', 'time'] as const;
export type Way = (typeof WAYS)[number];

/** How the conversations are shown. The choice counts for all projects. */
export function useWay() {
  const [way, setWay] = useState<Way>(() => {
    const known = WAYS.find((one) => one === localStorage.getItem(WAY)) ?? 'list';
    return (known === 'map' || known === 'time') && !matchMedia(WIDE).matches ? 'list' : known;
  });
  const choose = (next: Way) => {
    localStorage.setItem(WAY, next);
    setWay(next);
  };
  return { way, choose };
}

export const PARTS = ['cards', 'talks', 'desks'] as const;
export type BoardPart = (typeof PARTS)[number];

/** Whether the board shows its cards, the conversations behind them or their desks, and which one is open. */
export function useBoardParts(project: Project) {
  const [part, setPart] = useState<BoardPart>(() =>
    wantsDesks(project.id) ? 'desks' : (PARTS.find((one) => one === localStorage.getItem(SHOWN + project.id)) ?? 'cards'),
  );
  const [requested, request] = useState(() => ({ desk: requestedDesk(project.id) }));
  const [opened, open] = useState<ActorId | null>(null);
  const show = (next: BoardPart) => {
    localStorage.setItem(SHOWN + project.id, next);
    request({ desk: undefined });
    setPart(next);
  };
  // As with `visit`, the next visit begins where the user chose to.
  useEffect(() => showsDesks(project.id), [project.id]);
  useOpenDesks(
    project.id,
    useCallback((desk?: string | null) => {
      request({ desk });
      setPart('desks');
      showsDesks(project.id);
    }, [project.id]),
  );
  return {
    part,
    requested,
    show,
    opened,
    open,
    /** From a card to a conversation behind it. The next visit begins where the user chose to. */
    visit: (id: ActorId) => {
      request({ desk: undefined });
      setPart('talks');
      open(id);
    },
  };
}

/**
 * How much runs in the background behind each card. Only conversations with
 * news within the hour are read for it, and only while the cards are shown.
 */
export function useRunning(project: Project, read: Agent[], isShown: boolean) {
  const url = `/projects/${project.id}/board/work`;
  const key = isShown && read.length ? `${url} now ${read.join()}` : null;
  const { data } = useResource(key, () => api.get<WorkView>(url, { lately: 'now' }), FRESH_CARDS, sameContent);
  return (card: Card) => runningBehind(data?.actors ?? [], card);
}

/** Everybody who worked in the project lately. */
export function useConversations(project: Project, state: BoardState) {
  const [all, setAll] = useState(false);
  const url = `/projects/${project.id}/board/work`;
  const found = useResource(`${url} ${all} ${state.sources.read.join()}`, () => api.get<WorkView>(url, { lately: all ? 'all' : 'week' }), FRESH, sameContent);
  // The list stays while the older ones are read.
  const last = useRef<WorkView | undefined>(undefined);
  if (found.data) last.current = found.data;
  const view = found.data ?? last.current;
  const archive = useTalkArchive(project, found.reload);
  // What was put into the trash or back, also from the board or by an undo.
  const trash = state.board?.trash.map((item) => item.talk).join() ?? '';
  const known = useRef(trash);
  useEffect(() => {
    if (known.current === trash) return;
    known.current = trash;
    void found.reload();
  }, [trash]);
  const actors = view?.actors ?? [];
  const bonds = view?.bonds ?? [];
  const cards = state.board?.cards ?? [];
  return {
    found,
    view,
    archive,
    actors,
    groups: byAgent(actors),
    all,
    showAll: () => setAll(true),
    /** Also by an id that a card remembers from an older record. */
    named: (id: ActorId) => actors.find((actor) => goesBy(actor, id)),
    branches: (id: ActorId) => branchesOf(actors, id),
    bonds,
    ties: (id: ActorId) => tiesOf(bonds, actors, id),
    /** The lines of a map that no record names. */
    drawn: drawnOf(bonds, actors),
    helpers: (actor: WorkActor) => helpersOf(actors, actor).length,
    cards: (actor: WorkActor) => cardsOf(cards, actor),
    /** What it is about, in the words of its own card. */
    about: (actor: WorkActor) => cardsOf(cards, actor).find((card) => card.origin === 'talk' && card.note)?.note,
    features: (actor: WorkActor) => featuresOf(cardsOf(cards, actor)),
  };
}

export type Conversations = ReturnType<typeof useConversations>;

/** One of them in detail. What it did, one thing after the other, is not shown yet. */
export function useConversation(project: Project, { agent, id }: ActorId) {
  const url = `/projects/${project.id}/board/work/${agent}/${encodeURIComponent(id)}`;
  return useResource(url, () => api.get<WorkPage>(url, { limit: 1 }), FRESH, sameContent);
}

/** How many commands and helpers there are beside a conversation, by their end. Empty without any. */
export function useBesideLine() {
  const { t } = useI18n();
  return ({ beside }: WorkActor) => {
    const parts = ENDS.filter((end) => beside[end] > 0).map((end) => t(`talks.beside_${end}`, { count: beside[end] }));
    return parts.length ? t('talks.beside', { what: parts.join(' · ') }) : '';
  };
}

/** Draws again from time to time while something runs, because its time grows. */
export function useClock(isRunning: boolean) {
  const [, tick] = useState(0);
  useEffect(() => {
    if (!isRunning) return;
    const timer = setInterval(() => tick((count) => count + 1), FRESH);
    return () => clearInterval(timer);
  }, [isRunning]);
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
