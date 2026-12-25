import { useEffect, useMemo, useRef, useState } from 'react';
import { api } from '../api/client';
import type { Board, Card, CardName, NamingCost, Project, Stage } from '../api/types';
import { useI18n } from '../i18n';
import { useResource } from '../lib/useResource';
import type { Changes } from './boardOrder';
import { useShell } from './shell';

/** Of one request, as in `domain/board/naming.rs`. */
export const MOST_NAMES = 40;

/** What is under way comes first, because it is read most often. */
const ORDER: Stage[] = ['doing', 'review', 'planned', 'idea', 'done'];

/** Titles by a model: which cards can get one, and taking over what the user agreed to. */
export function useCardNames({ base, board, change, undo }: Changes) {
  const { t } = useI18n();
  const { notify } = useShell();
  const [isOpen, setOpen] = useState(false);
  const cards = useMemo(() => {
    const all = board?.cards.filter(({ origin }) => origin === 'talk' || origin === 'leftover') ?? [];
    return ORDER.flatMap((stage) => all.filter((card) => card.stage === stage));
  }, [board]);
  const put = (names: CardName[]) => api.put<Board>(`${base}/names`, { names });
  return {
    cards,
    isOpen,
    open: () => setOpen(true),
    close: () => setOpen(false),
    take: async (names: CardName[]) => {
      const before = names.flatMap(({ card }) => {
        const old = board?.cards.find(({ id }) => id === card);
        return old ? [{ card, title: old.title, note: old.note }] : [];
      });
      if (!(await change('names', () => put(names)))) return false;
      notify({ tone: 'ok', title: t('board.names_done', { count: names.length }), action: undo(() => put(before)) });
      return true;
    },
  };
}

/** A proposal next to what the card says now. */
export interface Proposal {
  card: Card;
  title: string;
  note: string;
  /** Whether the user wants it. */
  wanted: boolean;
}

/** The window: picking cards, seeing what is sent, then comparing. */
export function useNaming(project: Project, cards: Card[]) {
  const { language } = useI18n();
  const { assist, fail } = useShell();
  // What somebody changed by hand is only sent if they ask for it.
  const [picked, pick] = useState(() => cards.filter((card) => !card.renamed).slice(0, MOST_NAMES).map(({ id }) => id));
  const [proposals, setProposals] = useState<Proposal[] | null>(null);
  const [asking, setAsking] = useState(false);
  const running = useRef<AbortController | null>(null);
  useEffect(() => () => running.current?.abort(), []);

  // A scan can take cards away in the meantime.
  const chosen = picked.filter((id) => cards.some((card) => card.id === id));
  const fits = chosen.length > 0 && chosen.length <= MOST_NAMES;
  const body = JSON.stringify({ cards: chosen, language });
  /** The choice, once the user pauses. */
  const [settled, setSettled] = useState(body);
  useEffect(() => {
    const timer = setTimeout(() => setSettled(body), 300);
    return () => clearTimeout(timer);
  }, [body]);
  const cost = useResource(fits && settled === body ? body : null, () =>
    api.post<NamingCost>(`/projects/${project.id}/board/names/preview`, { cards: chosen, language }),
  );

  const ask = async () => {
    const controller = new AbortController();
    running.current = controller;
    setAsking(true);
    try {
      const names = await assist<CardName[]>(project, 'names', { cards: chosen, language }, () => {}, controller.signal);
      const found = names?.flatMap(({ card: id, title, note }) => {
        const card = cards.find((one) => one.id === id);
        return card ? [{ card, title, note, wanted: true }] : [];
      });
      if (found) setProposals(found);
    } catch (error) {
      fail(error, () => void ask());
    } finally {
      running.current = null;
      setAsking(false);
    }
  };
  const wanted = proposals?.filter((one) => one.wanted && one.title.trim()) ?? [];
  return {
    chosen,
    fits,
    pickAll: (all: boolean) => pick(all ? cards.slice(0, MOST_NAMES).map(({ id }) => id) : []),
    toggle: (id: string, on: boolean) => pick(on ? [...chosen, id] : chosen.filter((other) => other !== id)),
    cost,
    asking,
    ask,
    stop: () => running.current?.abort(),
    proposals,
    change: (id: string, part: Partial<Proposal>) =>
      setProposals((list) => list?.map((one) => (one.card.id === id ? { ...one, ...part } : one)) ?? null),
    back: () => setProposals(null),
    /** What the user agrees to. */
    wanted: wanted.map(({ card, title, note }): CardName => ({ card: card.id, title: title.trim(), note: note.trim() })),
  };
}

export type Naming = ReturnType<typeof useNaming>;
