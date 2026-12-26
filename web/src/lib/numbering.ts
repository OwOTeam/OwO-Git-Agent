import type { Board, Card } from '../api/types';

/** What it takes to name a card: after a reading, its id can belong to another one with the same words. */
export type Seen = Pick<Card, 'id' | 'numbering' | 'file'>;

/** Which board the ids in a request are from. */
export const seenBoard = ({ numbering }: { numbering: number }) => ({ 'x-board-numbering': String(numbering) });

/** The id that a card has on a newer board. `null` if nobody can say that. The same rule as in `domain/board/numbering.rs`. */
export function idNow(board: Pick<Board, 'numbering' | 'moved'>, { id, numbering, file }: Seen): string | null {
  // Only the ids of lines ever belong to something else.
  if (numbering === board.numbering || file?.line == null) return id;
  if (numbering + 1 !== board.numbering) return null;
  const now = board.moved[id];
  return now === undefined ? id : now;
}

/** The same card on a newer board. */
export function cardNow(board: Board | null | undefined, card: Seen): Card | undefined {
  const id = board && idNow(board, card);
  return id ? board.cards.find((one) => one.id === id) : undefined;
}
