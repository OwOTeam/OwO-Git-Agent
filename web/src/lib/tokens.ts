import type { Tokens, TokenSum } from '../api/types';
import { allTokens, costKind } from './usage';

/**
 * As they stand in a bar. What was read from the cache again comes last and is
 * grey: it is mostly by far the longest part, and the cheapest.
 */
export const TOKEN_KINDS = ['input', 'cache_write', 'output', 'cached'] as const satisfies (keyof Tokens)[];

/** What is there of a sum. The four kinds never overlap. */
export const partsOf = (tokens: Tokens) =>
  TOKEN_KINDS.filter((kind) => tokens[kind] > 0).map((kind) => ({ id: kind, value: tokens[kind] }));

/** Then the total alone looks much more expensive than it is. */
export const isMostlyCached = (tokens: Tokens) => tokens.cached * 2 > allTokens(tokens);

/** What can be said about its price through the API. */
export const wouldKind = ({ requests, would, unpriced }: TokenSum) => costKind({ requests, cost: would, unpriced });

/** The longest bar of a list fills its line. */
export const longest = (sums: TokenSum[]) => Math.max(1, ...sums.map(({ tokens }) => allTokens(tokens)));
