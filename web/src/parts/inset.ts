import type { CSSProperties } from 'react';

/** The names in the sidebar need the room, too. */
const DEEPEST = 3;

/** A row that belongs to the one above it. */
export const inset = (depth: number): CSSProperties | undefined =>
  depth ? { marginInlineStart: `${Math.min(depth, DEEPEST) * 16}px` } : undefined;
