import { useState } from 'react';
import type { Card } from '../api/types';
import { placeOf } from '../lib/places';
import type { BoardState, Draft } from './board';

/** One card in the dialog, with changes that are not saved yet. */
export function useCard(card: Card, state: BoardState) {
  const [draft, setDraft] = useState<Draft>({
    title: card.title,
    note: card.note,
    stage: placeOf(card),
    labels: card.labels,
    weight: card.own_weight,
  });
  const close = () => state.open(null);
  return {
    draft,
    // The label that is being typed is taken when the field is left, together with the click on "Save".
    change: (part: Partial<Draft>) => setDraft((before) => ({ ...before, ...part })),
    valid: draft.title.trim() !== '' && !state.lost,
    save: async () => {
      if (await state.saveAll(card, draft)) close();
    },
    drop: async () => {
      if (await state.saveAll(card, { ...draft, stage: 'dropped' })) close();
    },
    /** Before something else is shown: what was typed is kept. `false` if that did not work. */
    leave: async () => {
      const title = draft.title.trim() ? draft.title : card.title;
      const isSaved = await state.saveAll(card, { ...draft, title });
      if (isSaved) close();
      return isSaved;
    },
    remove: () => state.remove(card),
    close,
  };
}
