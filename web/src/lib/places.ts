import type { Card, Stage } from '../api/types';

/** The columns. What is put away or decided against is folded up below them. */
export const STAGES = ['idea', 'planned', 'doing', 'review', 'done'] as const;

/** Where a card can lie: in a column, folded up, or above the columns until somebody sorts it. */
export type Place = Stage | 'unsorted';

/** Its name in the translations. */
export const placeKey = (place: Place) => (place === 'unsorted' ? 'board.unsorted' : `board.stage_${place}`);

export const placeOf = (card: Card): Place => (card.unsorted ? 'unsorted' : card.stage);

/** Why a card cannot go somewhere. There is a sentence for each: `board.refuse_…`. */
export type Refusal = 'finished' | 'talk' | 'leftover' | 'model' | 'manual';

export function refusalOf(card: Card, place: Place): Refusal | null {
  // Old ticks are over, so there is nothing left to plan about them.
  if (card.finished.length) return place === 'done' || place === 'archived' ? null : 'finished';
  // Only plans in files can wait to be sorted. Of the others, the program or the user knows where they are.
  if (place === 'unsorted' && card.origin !== 'file') return card.origin;
  return null;
}

/** Everywhere the card can go, for a list to choose from. */
export function placesFor(card: Card): Place[] {
  const all: Place[] = ['unsorted', ...STAGES, 'archived', 'dropped'];
  return all.filter((place) => !refusalOf(card, place));
}
