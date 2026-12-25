import { describe, expect, it } from 'vitest';
import type { Card } from '../src/api/types';
import { placesFor, refusalOf } from '../src/lib/places';

const card = (part: Partial<Card>) => ({ origin: 'file', stage: 'planned', unsorted: false, finished: [], ...part }) as Card;

describe('where a card can go', () => {
  it('lets a plan from a file go everywhere', () => {
    expect(placesFor(card({}))).toEqual(['unsorted', 'idea', 'planned', 'doing', 'review', 'done', 'archived', 'dropped']);
  });

  it('lets only plans from files wait to be sorted, and says why', () => {
    for (const origin of ['talk', 'leftover', 'model', 'manual'] as const) {
      expect(refusalOf(card({ origin }), 'unsorted')).toBe(origin);
      expect(placesFor(card({ origin }))).toEqual(['idea', 'planned', 'doing', 'review', 'done', 'archived', 'dropped']);
    }
  });

  it('keeps what was over long ago among what is over', () => {
    const old = card({ stage: 'done', finished: [{ title: 'Sort by name' }] });
    expect(placesFor(old)).toEqual(['done', 'archived']);
    expect(refusalOf(old, 'unsorted')).toBe('finished');
    expect(refusalOf(old, 'dropped')).toBe('finished');
  });
});
