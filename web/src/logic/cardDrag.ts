import { useState, type DragEvent } from 'react';
import { gapAt, isSamePlace, type Beside } from '../lib/dropPlace';
import { placeOf, refusalOf, type Place, type Refusal } from '../lib/places';
import type { BoardState } from './board';

interface Over {
  refusal: Refusal | null;
  beside: Beside | null;
}

const isSame = (one: Over | null, other: Over) => JSON.stringify(one) === JSON.stringify(other);

/** Where the cards are that something can go next to. */
const boxesIn = (area: Element, near: string[]) =>
  [...area.querySelectorAll<HTMLElement>('li[data-card]')]
    .filter((item) => near.includes(item.dataset.card!))
    .map((item) => {
      const { left, top, right, bottom } = item.getBoundingClientRect();
      return { id: item.dataset.card!, left, top, right, bottom };
    });

/**
 * A part of the board that takes cards. `over` while one is held above it that
 * may go there, `refusal` while it may not, and `beside` for the gap it would
 * go into. What is folded up has no gaps: there the order says nothing.
 */
export function useCardDrop(state: BoardState, place: Place) {
  const [over, setOver] = useState<Over | null>(null);
  const isSorted = place !== 'archived' && place !== 'dropped';

  const gap = (event: DragEvent): Beside | null => {
    const card = state.held();
    if (!card || !isSorted) return null;
    const isHome = placeOf(card) === place;
    // With another rule, the rule says where a card stands that comes from elsewhere.
    if (!isHome && state.order.rule !== 'mine') return null;
    // In groups, it goes to the others of its own.
    const order = state.order.around(card, place).map(({ id }) => id);
    const near = order.filter((id) => id !== card.id);
    const beside = gapAt(boxesIn(event.currentTarget, near), event.clientX, event.clientY);
    return beside && isHome && isSamePlace(order, card.id, beside) ? null : beside;
  };

  const area = {
    onDragOver: (event: DragEvent) => {
      // Files from outside are not for the board.
      const card = state.held();
      if (!card) return;
      const refusal = refusalOf(card, place);
      if (!refusal) event.preventDefault();
      const next = { refusal, beside: refusal ? null : gap(event) };
      setOver((before) => (isSame(before, next) ? before : next));
    },
    // Also sent when a card is let go where it may not go.
    onDragLeave: (event: DragEvent) => {
      if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOver(null);
    },
    onDrop: (event: DragEvent) => {
      event.preventDefault();
      const beside = gap(event);
      setOver(null);
      void state.move(event.dataTransfer.getData('text/plain'), place, beside);
    },
  };
  return { over: over !== null && !over.refusal, refusal: over?.refusal ?? null, beside: over?.beside ?? null, area };
}

/** On which side of a card the gap is, for a line there. */
export const sideOf = (id: string, beside: Beside | null) =>
  beside && 'before' in beside ? (beside.before === id ? 'before' : undefined) : beside?.after === id ? 'after' : undefined;
