import { useState, type DragEvent } from 'react';
import { refusalOf, type Place, type Refusal } from '../lib/places';
import type { BoardState } from './board';

/**
 * A part of the board that takes cards. `over` while one is held above it that
 * may go there, `refusal` while it may not.
 */
export function useCardDrop(state: BoardState, place: Place) {
  const [over, setOver] = useState<Refusal | true | null>(null);
  const area = {
    onDragOver: (event: DragEvent) => {
      // Files from outside are not for the board.
      const card = state.held();
      if (!card) return;
      const refusal = refusalOf(card, place);
      if (!refusal) event.preventDefault();
      setOver(refusal ?? true);
    },
    // Also sent when a card is let go where it may not go.
    onDragLeave: (event: DragEvent) => {
      if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOver(null);
    },
    onDrop: (event: DragEvent) => {
      event.preventDefault();
      setOver(null);
      state.move(event.dataTransfer.getData('text/plain'), place);
    },
  };
  return { over: over === true, refusal: over === true ? null : over, area };
}
