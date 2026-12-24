import { describe, expect, it } from 'vitest';
import type { Leak } from '../src/api/leaks';
import { groupOf, inGroups } from '../src/lib/leaks';

const leak = (more: Partial<Leak>) => ({ id: 'a', certain: true, reach: 'public', answer: 'open', ...more }) as Leak;

describe('secrets in the history', () => {
  it('says what has to be done about each', () => {
    expect(groupOf(leak({}))).toBe('urgent');
    // Nobody knows who can read it, so it counts as public.
    expect(groupOf(leak({ reach: 'unknown' }))).toBe('urgent');
    expect(groupOf(leak({ answer: 'later' }))).toBe('urgent');
    expect(groupOf(leak({ reach: 'local' }))).toBe('local');
    expect(groupOf(leak({ certain: false }))).toBe('ask');
    expect(groupOf(leak({ certain: false, answer: 'not_secret' }))).toBe('done');
    expect(groupOf(leak({ answer: 'replaced' }))).toBe('done');
  });

  it('puts the urgent ones first and leaves out empty groups', () => {
    const groups = inGroups([leak({ answer: 'replaced' }), leak({ id: 'b' })]);
    expect(groups.map(({ group }) => group)).toEqual(['urgent', 'done']);
    expect(inGroups([])).toEqual([]);
  });
});
