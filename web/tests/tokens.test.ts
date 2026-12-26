import { describe, expect, it } from 'vitest';
import type { TokenSum } from '../src/api/types';
import { isMostlyCached, longest, partsOf, wouldKind } from '../src/lib/tokens';
import { allTokens } from '../src/lib/usage';

const tokens = { input: 10, cached: 900, cache_write: 60, output: 30 };
const sum: TokenSum = { requests: 3, tokens, untold: 0, would: 5, unpriced: 0 };

describe('tokens of a project', () => {
  it('has parts that fill the bar, the cheapest last', () => {
    const parts = partsOf(tokens);
    expect(parts.map(({ id }) => id)).toEqual(['input', 'cache_write', 'output', 'cached']);
    expect(parts.reduce((all, { value }) => all + value, 0)).toBe(allTokens(tokens));
    // Nothing is not drawn: every part has a smallest width.
    expect(partsOf({ ...tokens, cache_write: 0 }).map(({ id }) => id)).toEqual(['input', 'output', 'cached']);
  });

  it('says when the total misleads', () => {
    expect(isMostlyCached(tokens)).toBe(true);
    expect(isMostlyCached({ ...tokens, cached: 100 })).toBe(false);
    expect(isMostlyCached({ input: 0, cached: 0, cache_write: 0, output: 0 })).toBe(false);
  });

  it('never calls an unknown price nothing', () => {
    expect(wouldKind(sum)).toBe('known');
    expect(wouldKind({ ...sum, unpriced: 1 })).toBe('part');
    expect(wouldKind({ ...sum, unpriced: 3, would: 0 })).toBe('unknown');
  });

  it('compares the lines of a list with the longest', () => {
    expect(longest([sum, { ...sum, tokens: { ...tokens, cached: 0 } }])).toBe(1000);
    // Without any tokens, there is still something to divide by.
    expect(longest([])).toBe(1);
  });
});
