import { useEffect, useState } from 'react';
import { api, ApiError } from '../api/client';
import type { Board, Card } from '../api/types';
import { cardNow, idNow, seenBoard, type Seen } from '../lib/numbering';

/**
 * Every request about a card goes through here. It says on which board the user
 * saw the card, and the program finds out which one that is now, or refuses.
 */
export function cardRequests(project: string) {
  const url = ({ id }: Seen, part: string) => `/projects/${project}/board/cards/${id}${part}`;
  return {
    put: (card: Seen, part: string, body: unknown) => api.put<Board>(url(card, part), body, seenBoard(card)),
    post: <T = Board>(card: Seen, part: string, body?: unknown) => api.post<T>(url(card, part), body, seenBoard(card)),
    remove: (card: Seen) => api.remove<Board>(url(card, ''), seenBoard(card)),
  };
}

/** If the board on the page was too old, nothing has happened, and the user decides again with a new one. */
export const onRefusal = (reload: () => Promise<void>) => async (error: unknown) => {
  const isOutdated = error instanceof ApiError && (error.code === 'file_changed' || error.code === 'unknown_card');
  if (isOutdated) await reload().catch(() => undefined);
  throw error;
};

/** The card that a window is about, whatever its id is on the next board. */
export function useHeldCard(board: Board | null) {
  const [held, setHeld] = useState<{ card: Card; key: number } | null>(null);
  // If nobody can say which card it is, the window stays with what was typed. Saving is refused then.
  const isUnclear = held && board && idNow(board, held.card) === null;
  const card = held && (isUnclear ? held.card : cardNow(board, held.card));
  // From one board to the next, the way is known. Over several of them, it is not.
  useEffect(() => {
    if (card && held && card !== held.card) setHeld({ ...held, card });
  }, [card, held]);
  return {
    card: card ?? undefined,
    /** Stays the same while the window is open. */
    key: held?.key,
    hold: (id: string | null) => {
      const next = board?.cards.find((one) => one.id === id);
      setHeld((last) => (next ? { card: next, key: (last?.key ?? 0) + 1 } : null));
    },
  };
}
