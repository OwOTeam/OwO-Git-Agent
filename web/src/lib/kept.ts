import { useCallback, useReducer } from 'react';
import { sameContent } from './useResource';
import { keepsText } from './unsaved';

/** What was typed or decided and not sent yet, by what it belongs to. */
const kept = new Map<string, unknown>();
keepsText(() => kept.size > 0);

/**
 * Like `useState`, but the value outlives the view: opening another tab or
 * project and coming back shows it again. Setting it back to `empty` forgets
 * it. Only for one view at a time, because others are not told.
 */
export function useKept<T>(key: string, empty: T): [T, (next: T | ((old: T) => T)) => void] {
  const [, redraw] = useReducer((count: number) => count + 1, 0);
  const value = kept.has(key) ? (kept.get(key) as T) : empty;
  const blank = JSON.stringify(empty);
  const set = useCallback(
    (next: T | ((old: T) => T)) => {
      const start = JSON.parse(blank) as T;
      const old = kept.has(key) ? (kept.get(key) as T) : start;
      const fresh = typeof next === 'function' ? (next as (old: T) => T)(old) : next;
      if (sameContent(fresh, start)) kept.delete(key);
      else kept.set(key, fresh);
      redraw();
    },
    [key, blank],
  );
  return [value, set];
}
