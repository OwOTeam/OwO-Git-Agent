import type { Board, Card } from '../api/types';

/** What it takes to name a card: after a reading, its id can belong to another one with the same words. */
export type Seen = Pick<Card, 'id' | 'numbering' | 'file' | 'line'>;

/** Which board the ids in a request are from. */
export const seenBoard = ({ numbering }: { numbering: number }) => ({ 'x-board-numbering': String(numbering) });

/** The id that a card has on a newer board. `null` if nobody can say that. The same rule as in `domain/board/numbering.rs`. */
export function idNow(board: Pick<Board, 'numbering' | 'moved'>, { id, numbering, file }: Omit<Seen, 'line'>): string | null {
  if (numbering === board.numbering) return id;
  const now = numbering + 1 === board.numbering ? board.moved[id] : undefined;
  // Only the ids of lines ever belong to something else. Two cards of one
  // conversation can become one, and then the id of the other leads to it.
  if (file?.line == null) return now ?? id;
  if (numbering + 1 !== board.numbering) return null;
  return now === undefined ? id : now;
}

/** The same card on a newer board. If its id does not say that, a line with words of its own does. */
export function cardNow(board: Board | null | undefined, card: Seen): Card | undefined {
  if (!board) return undefined;
  const id = idNow(board, card);
  const known = board.cards.find((one) => one.id === id);
  const { line } = card;
  if (known || !line?.alone) return known;
  return board.cards.find((one) => one.line?.alone && one.line.path === line.path && one.line.text === line.text);
}

/** Why a window has no card any more: it is gone, or several can be meant. */
export type Lost = 'gone' | 'unclear';

/**
 * The card that somebody holds in a window or in the hand. If other lines had
 * the same words and the file has changed, nobody knows whether the line that
 * its id leads to is still the one that was seen.
 */
export function heldCard(board: Board, held: Card): { card: Card; lost: null } | { card: null; lost: Lost } {
  const card = cardNow(board, held);
  const { line } = held;
  // A line that was the only one can have got a twin meanwhile.
  const isAlone = line?.alone && card?.line?.alone !== false;
  if (card && (!line || isAlone || line.file === card.line?.file)) return { card, lost: null };
  return { card: null, lost: card || idNow(board, held) === null ? 'unclear' : 'gone' };
}
