import { useState, type DragEvent } from 'react';
import type { BoardState, Place } from './board';

/** A part of the board that takes cards. `over` while one is held above it. */
export function useCardDrop(state: BoardState, place: Place) {
  const [over, setOver] = useState(false);
  const area = {
    onDragOver: (event: DragEvent) => {
      if (!state.takes(place)) return;
      event.preventDefault();
      setOver(true);
    },
    onDragLeave: (event: DragEvent) => {
      if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOver(false);
    },
    onDrop: (event: DragEvent) => {
      event.preventDefault();
      setOver(false);
      state.move(event.dataTransfer.getData('text/plain'), place);
    },
  };
  return { over, area };
}
