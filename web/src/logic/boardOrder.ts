import { useState } from 'react';
import { api } from '../api/client';
import type { Board, BoardRule, Card } from '../api/types';
import { useI18n } from '../i18n';
import { stepFrom, type Beside } from '../lib/dropPlace';
import { placeOf } from '../lib/places';
import { cardTitle } from './cardWords';
import { useShell, type Notice } from './shell';

/** What the parts of the board use to change it. Every change answers with the whole board. */
export interface Changes {
  base: string;
  board: Board | null;
  change: (name: string, action: () => Promise<Board>) => Promise<boolean>;
  undo: (action: () => Promise<Board>) => Notice['action'];
}

const RULES: BoardRule[] = ['mine', 'weight', 'suggested', 'recent', 'first'];

/** In which order the cards stand, and moving one by hand. */
export function useBoardOrder({ base, board, change, undo }: Changes, shown: Card[]) {
  const { t } = useI18n();
  const { notify } = useShell();
  /** Read aloud after a step with the keyboard, because nothing else says it. */
  const [said, setSaid] = useState('');
  const rule = board?.order.rule ?? 'weight';
  const send = (next: BoardRule, mine: string[] | null = null) => api.put<Board>(`${base}/order`, { rule: next, mine });

  const place = async (card: Card, beside: Beside) => {
    const before = board!.order;
    const { stage, unsorted } = card;
    const put = () => api.put<Board>(`${base}/cards/${card.id}/place`, { stage, unsorted, ...beside });
    if (!(await change('place', put))) return;
    if (before.rule === 'mine') return;
    // It was sorted by a rule until now, and other cards stay where the user saw them.
    notify({
      tone: 'info',
      title: t('board.order_by_hand'),
      action: undo(() => send(before.rule, before.mine)),
    });
  };
  /** The cards around it that can be seen, in their order. */
  const around = (card: Card) => shown.filter((other) => placeOf(other) === placeOf(card));
  const stepOf = (card: Card, by: 1 | -1) =>
    card.stage === 'archived' || card.stage === 'dropped' ? null : stepFrom(around(card).map(({ id }) => id), card.id, by);

  return {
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
      await place(card, beside);
      setSaid(t('board.stepped', { title: cardTitle(card, t), at, all: list.length }));
    },
    said,
    /** Makes the proposal of a model the order of the user. */
    adopt: async () => {
      const before = board!.order;
      if (!(await change('order', () => send('mine', board!.cards.map(({ id }) => id))))) return;
      notify({
        tone: 'ok',
        title: t('board.order_adopted'),
        action: undo(() => send(before.rule, before.mine)),
      });
    },
  };
}
