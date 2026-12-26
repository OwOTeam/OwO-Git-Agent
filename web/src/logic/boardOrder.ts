import { useMemo, useState } from 'react';
import { api } from '../api/client';
import type { Board, BoardRule, Card, Project } from '../api/types';
import { useI18n } from '../i18n';
import { groupKey, GROUPINGS, inGroups, type Grouping } from '../lib/cardGroups';
import { stepFrom, type Beside } from '../lib/dropPlace';
import { seenBoard } from '../lib/numbering';
import { placeOf, type Place } from '../lib/places';
import type { cardRequests } from './cardRequests';
import { cardTitle } from './cardWords';
import { useShell, type Notice } from './shell';

/** What the parts of the board use to change it. Every change answers with the whole board. */
export interface Changes {
  base: string;
  /** For everything that is about one card. */
  cards: ReturnType<typeof cardRequests>;
  board: Board | null;
  change: (name: string, action: () => Promise<Board>) => Promise<boolean>;
  undo: (action: () => Promise<Board>) => Notice['action'];
  /** Says what went wrong, and reads the board again if it was too old. */
  refused: (error: unknown) => Promise<void>;
}

const GROUPED = 'owo-board-groups:';

const RULES: BoardRule[] = ['mine', 'weight', 'suggested', 'recent', 'first'];

/** In which order and which groups the cards stand, and moving one by hand. */
export function useBoardOrder(project: Project, { base, cards, board, change, undo }: Changes, found: Card[]) {
  const { t } = useI18n();
  const { notify } = useShell();
  /** Read aloud after a step with the keyboard, because nothing else says it. */
  const [said, setSaid] = useState('');
  const [grouping, setGrouping] = useState<Grouping>(() => {
    const last = localStorage.getItem(GROUPED + project.id);
    return GROUPINGS.find((one) => one === last) ?? 'none';
  });
  /** All cards that can be seen, as they stand. */
  const shown = useMemo(() => inGroups(found, grouping), [found, grouping]);
  const rule = board?.order.rule ?? 'weight';
  const send = (next: BoardRule, mine: string[] | null = null) =>
    api.put<Board>(`${base}/order`, { rule: next, mine }, board ? seenBoard(board) : {});

  /** An order that the user made earlier is gone by it, so the way back stays until it is closed. */
  const told = (title: string, before: Board['order']) => ({
    title: before.mine.length ? t('board.order_replaced') : title,
    stays: before.mine.length > 0,
    action: undo(() => send(before.rule, before.mine)),
  });
  const place = async (card: Card, beside: Beside) => {
    const before = board!.order;
    const { stage, unsorted } = card;
    const put = () => cards.put(card, '/place', { stage, unsorted, ...beside });
    if (!(await change('place', put))) return false;
    if (before.rule === 'mine') return true;
    // It was sorted by a rule until now, and other cards stay where the user saw them.
    notify({ tone: 'info', ...told(t('board.order_by_hand'), before) });
    return true;
  };
  /** The cards that can stand next to it in a column: those of its group, in their order. */
  const around = (card: Card, place: Place = placeOf(card)) =>
    shown.filter((other) => placeOf(other) === place && groupKey(other, grouping) === groupKey(card, grouping));
  const stepOf = (card: Card, by: 1 | -1) =>
    card.stage === 'archived' || card.stage === 'dropped' ? null : stepFrom(around(card).map(({ id }) => id), card.id, by);

  return {
    shown,
    grouping,
    group: (by: Grouping) => {
      localStorage.setItem(GROUPED + project.id, by);
      setGrouping(by);
    },
    rule,
    rules: RULES.filter((one) => one !== 'suggested' || board?.order.suggested_at),
    choose: (next: BoardRule) => void change('order', () => send(next)),
    place,
    around,
    canStep: (card: Card, by: 1 | -1) => stepOf(card, by) !== null,
    step: async (card: Card, by: 1 | -1) => {
      const beside = stepOf(card, by);
      if (!beside) return;
      const list = around(card);
      const at = list.findIndex(({ id }) => id === card.id) + by + 1;
      if (await place(card, beside)) setSaid(t('board.stepped', { title: cardTitle(card, t), at, all: list.length }));
    },
    said,
    /** Makes the proposal of a model the order of the user. */
    adopt: async () => {
      const before = board!.order;
      if (!(await change('order', () => send('mine', board!.cards.map(({ id }) => id))))) return;
      notify({ tone: 'ok', ...told(t('board.order_adopted'), before) });
    },
  };
}
